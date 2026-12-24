use std::collections::{BTreeSet, HashMap};

use laravel::OrAbort;
use laravel::db::{self, Driver, col};
use laravel::lang;
use laravel::model::{create, model, row, update};
use laravel::time::Timestamp;
use laravel::validation::{Field, RuleError, Sometimes, ValidationRule, invalid};
use unicode_security::skeleton;

use crate::actor::Actor;
use crate::events::{RoleCreated, RoleDeleted, RoleState, RoleUpdated};
use crate::grant::{ensure_may_grant_for, ensure_may_take_for, ensure_may_take_switched_off_for};
use crate::kept::KeptForSelf;
use crate::messages::{NAME_TAKEN, PERMISSIONS_AS_LIST, SYSTEM_ROLE_LOCKED, UNKNOWN_ROLE};
use crate::user::HolderKinds;
use crate::{Catalog, HasPermissions, HolderTables, Permission, holdings};

/// A role's name and permissions, whole, as a new role or one replaced with `PUT` has them.
///
/// Anything else that sets roles reads them so too, such as a tool of an MCP server. Its rules run without a request.
#[laravel::input]
#[derive(Debug)]
#[validate(authenticated)]
pub struct RoleInput {
    /// The role's name, unique among roles, without control characters such as NUL nor format characters such as a
    /// right-to-left override, apart from the zero width joiner and non-joiner that some scripts and emoji need, else
    /// [`INVISIBLE_CHARACTERS`](crate::INVISIBLE_CHARACTERS).
    #[validate(
        required,
        max_length(255),
        not_regex(r"[\p{Cc}\p{Cf}&&[^\x{200C}\x{200D}]]")
            .message("The :attribute field can't contain control or invisible characters.")
    )]
    pub name: String,
    /// The names of the permissions it grants, each declared in the [`Catalog`]; `[]` for none. A request that leaves
    /// them out or sends `null` fails with [`PERMISSIONS_AS_LIST`].
    #[validate(Listed, distinct)]
    pub permissions: Vec<String>,
}

/// What a partial change of a role sends, as `PATCH` does or a tool of an MCP server may: the name, and the
/// permissions only when they change. Left out, the role keeps what it grants; `[]` takes it all.
#[laravel::input]
#[derive(Debug, Clone)]
#[validate(authenticated)]
pub struct RoleChanges {
    /// As [`RoleInput::name`].
    #[validate(
        required,
        max_length(255),
        not_regex(r"[\p{Cc}\p{Cf}&&[^\x{200C}\x{200D}]]")
            .message("The :attribute field can't contain control or invisible characters.")
    )]
    pub name: String,
    /// As [`RoleInput::permissions`], or left out to keep them. `null` fails with [`PERMISSIONS_AS_LIST`].
    #[validate(Listed, distinct)]
    pub permissions: Sometimes<Vec<String>>,
}

/// Fails with [`PERMISSIONS_AS_LIST`] unless the field is a list, `[]` included: left out where it's needed, or
/// `null`.
pub(crate) struct Listed;

impl ValidationRule for Listed {
    fn validate(&self, field: &Field<'_>) -> impl Future<Output = Result<(), RuleError>> + Send {
        std::future::ready(match field.value {
            Some(value) if value.as_array().is_some() => Ok(()),
            _ => Err(field.reject(PERMISSIONS_AS_LIST)),
        })
    }

    fn implicit(&self) -> bool {
        true
    }
}

impl RoleChanges {
    /// The role as these changes leave it, when it grants `before` now.
    #[must_use]
    pub fn onto(&self, before: &[Permission]) -> RoleInput {
        RoleInput {
            name: self.name.clone(),
            permissions: match &self.permissions {
                Sometimes::Present(names) => names.clone(),
                Sometimes::Missing => before.iter().map(|permission| permission.name().to_owned()).collect(),
            },
        }
    }
}

/// A named bundle of permissions, such as "Sales", that users are given.
#[model]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub struct Role {
    /// The role's key.
    pub id: i64,
    /// The unique name people see.
    pub name: String,
    /// A system role, such as an application's "Administrator", grants every permission of the
    /// [`Catalog`](crate::Catalog), read from the code on each request, so permissions of new modules
    /// come with it. The role pages show it locked: it can't be renamed, changed or deleted there,
    /// but is given to users like any other. Only the application marks a role as a system role,
    /// when it creates it; its own permission entries are ignored.
    #[default]
    pub is_system: bool,
    /// When the role was created.
    #[cfg_attr(feature = "typescript", ts(as = "String"))]
    pub created_at: Timestamp,
    /// When the role last changed.
    #[cfg_attr(feature = "typescript", ts(as = "String"))]
    pub updated_at: Timestamp,
}

#[model]
pub(crate) struct RolePermission {
    pub(crate) id: i64,
    pub(crate) role_id: i64,
    pub(crate) permission: String,
}

impl Role {
    /// Create a role from `input`, with its permissions, as `by`, who must hold each of them.
    ///
    /// # Errors
    ///
    /// A validation error on `name` with [`NAME_TAKEN`], or on `permissions` with
    /// [`UNDECLARED`](crate::UNDECLARED) or [`GRANT_EXCEEDS_OWN`](crate::GRANT_EXCEEDS_OWN); otherwise when the
    /// database can't be written.
    pub async fn create_as(by: &impl HasPermissions, input: RoleInput) -> laravel::Result<Self> {
        Self::create_for(Actor::of(by), input).await
    }

    pub(crate) async fn create_for(actor: Actor, input: RoleInput) -> laravel::Result<Self> {
        let permissions = granted(&input.permissions).await?;
        ensure_may_grant_for(actor, &[], &permissions).await?;

        db::transaction(async |_| {
            lock_role_changes().await?;
            ensure_name_free(&input.name, None).await?;
            let role = create!(Role { name: input.name }).await?;
            role.store_permissions(&[], &permissions).await?;
            RoleCreated {
                role_id: role.id,
                role: RoleState::new(&role.name, permissions),
            }
            .dispatch()
            .await?;

            Ok(role)
        })
        .await
    }

    /// Rename the role and replace its permissions, as `by`. All or nothing: undone when it would take a
    /// [kept permission](crate::PermissionsServiceProvider::keep_for_self) from `by`.
    ///
    /// Change one role in a transaction of your own, not several: a second change takes its role's row after the first
    /// one took the lock of role changes, the other way round from everywhere else, and may wait in a circle with a
    /// change running at the same time until the database ends one of them.
    ///
    /// # Errors
    ///
    /// A validation error on `role` with [`SYSTEM_ROLE_LOCKED`], on `name` with [`NAME_TAKEN`], or on
    /// `permissions` with [`UNDECLARED`](crate::UNDECLARED), [`KEPT_FOR_SELF`](crate::KEPT_FOR_SELF) or, for a
    /// permission it adds that `by` doesn't hold, [`GRANT_EXCEEDS_OWN`](crate::GRANT_EXCEEDS_OWN), or for one it
    /// takes away, [`TAKING_EXCEEDS_OWN`](crate::TAKING_EXCEEDS_OWN); otherwise when the database can't be written.
    pub async fn update_as(&mut self, by: &impl HasPermissions, input: RoleInput) -> laravel::Result<()> {
        self.update_for(Actor::of(by), input).await
    }

    /// Change the role as `by`, as [`update_as`](Self::update_as) does, with only what `changes` sends: left out,
    /// the role keeps what it grants.
    ///
    /// Change one role in a transaction of your own, not several, as with [`update_as`](Self::update_as).
    ///
    /// # Errors
    ///
    /// As [`update_as`](Self::update_as).
    pub async fn change_as(&mut self, by: &impl HasPermissions, changes: &RoleChanges) -> laravel::Result<()> {
        self.change_as_checking(by, changes, async |_| Ok(())).await
    }

    /// Change the role as [`change_as`](Self::change_as) does, once `check` lets it: `check` runs first under the
    /// lock of the role's row, in the transaction that changes it, and its error ends the change.
    ///
    /// What `check` reads about the role so stays true until the change is done, such as whether anyone holds it:
    /// giving someone the role waits for that lock. Let it read, and neither lock nor change anything: a check that
    /// locks another row, or changes another role, takes the locks in another order than everywhere else and may wait
    /// in a circle with a change at the same time, as with [`update_as`](Self::update_as).
    ///
    /// ```no_run
    /// # include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/holder.rs"));
    /// # use laravel::db::{self, col};
    /// # use laravel::validation::invalid;
    /// # use laravel_rust_permissions::{Role, RoleChanges};
    /// # async fn rename(me: &User, role: &mut Role, changes: &RoleChanges) -> laravel::Result<()> {
    /// role.change_as_checking(me, changes, async |role| {
    ///     let held = db::table("user_roles").filter(col("role_id").eq(role.id)).exists().await?;
    ///     if held {
    ///         invalid!(role => "A role people hold changes only in the browser.");
    ///     }
    ///     Ok(())
    /// })
    /// .await
    /// # }
    /// # fn main() {}
    /// ```
    ///
    /// # Errors
    ///
    /// The error of `check`, else as [`update_as`](Self::update_as).
    pub async fn change_as_checking(
        &mut self,
        by: &impl HasPermissions,
        changes: &RoleChanges,
        check: impl AsyncFnOnce(&Role) -> laravel::Result<()>,
    ) -> laravel::Result<()> {
        self.change_for(Actor::of(by), check, |before| changes.onto(before))
            .await
    }

    pub(crate) async fn update_for(&mut self, actor: Actor, input: RoleInput) -> laravel::Result<()> {
        self.change_for(actor, async |_| Ok(()), |_| input).await
    }

    /// Locks the role's row, lets `check` look at the role, reads what it grants, and saves what `input` makes of
    /// that, all in one transaction.
    async fn change_for(
        &mut self,
        actor: Actor,
        check: impl AsyncFnOnce(&Role) -> laravel::Result<()>,
        input: impl FnOnce(&[Permission]) -> RoleInput,
    ) -> laravel::Result<()> {
        ensure_not_system(self)?;

        db::transaction(async |_| {
            self.lock_for_change().await?;
            check(self).await?;
            let before = self.permissions().await?;

            Box::pin(self.update_from(actor, input(&before), before)).await
        })
        .await
    }

    /// [`update_for`](Self::update_for) for a caller that has locked the role's row, in the transaction this runs in,
    /// and read its permissions, `before`, under that lock.
    pub(crate) async fn update_from(
        &mut self,
        actor: Actor,
        input: RoleInput,
        before: Vec<Permission>,
    ) -> laravel::Result<()> {
        ensure_not_system(self)?;
        let permissions = granted(&input.permissions).await?;
        let added: Vec<Permission> = permissions
            .iter()
            .filter(|permission| !before.contains(permission))
            .copied()
            .collect();
        ensure_may_grant_for(actor, &[], &added).await?;
        let taken: Vec<Permission> = before
            .iter()
            .copied()
            .filter(|permission| !permissions.contains(permission))
            .collect();
        ensure_may_take_for(actor, &taken).await?;
        let before = RoleState::new(&self.name, before);
        let kept = laravel::resolve::<KeptForSelf>().await?;

        undone_whole(async {
            lock_role_changes().await?;
            ensure_name_free(&input.name, Some(self.id)).await?;
            let held = kept.held_for(actor).await?;

            update!(self { name: input.name }).await?;
            Box::pin(self.store_permissions(&before.permissions, &permissions)).await?;

            kept.ensure_still_held_for(actor, &held).await?;
            self.updated(before, permissions).await
        })
        .await
    }

    /// Delete the role as `by`, who must hold everything it grants; its holders lose that. Undone when it would take a
    /// [kept permission](crate::PermissionsServiceProvider::keep_for_self) from `by`.
    ///
    /// Change one role in a transaction of your own, not several: a second change takes its role's row after the first
    /// one took the lock of role changes, the other way round from everywhere else, and may wait in a circle with a
    /// change running at the same time until the database ends one of them.
    ///
    /// # Errors
    ///
    /// A validation error on `role` with [`SYSTEM_ROLE_LOCKED`]; with [`TAKING_EXCEEDS_OWN`](crate::TAKING_EXCEEDS_OWN)
    /// on `permissions` for a permission it grants that `by` doesn't hold, otherwise on `switched_off` for one of a
    /// [switched-off](Catalog::switched_off) group; on `permissions` with [`KEPT_FOR_SELF`](crate::KEPT_FOR_SELF);
    /// otherwise when the database can't be written.
    pub async fn delete_as(self, by: &impl HasPermissions) -> laravel::Result<()> {
        self.delete_as_checking(by, async |_| Ok(())).await
    }

    /// Delete the role as [`delete_as`](Self::delete_as) does, once `check` lets it: `check` runs first under the
    /// lock of the role's row, in the transaction that deletes it, and its error ends the deletion. What it reads
    /// about the role so stays true until the role is gone, as with
    /// [`change_as_checking`](Self::change_as_checking).
    ///
    /// # Errors
    ///
    /// The error of `check`, else as [`delete_as`](Self::delete_as). The role form adds to an error on `permissions`
    /// the permissions the role grants that the person deleting doesn't hold, as it does to the package's own: fail
    /// `check` on another field when that list doesn't fit its message.
    pub async fn delete_as_checking(
        self,
        by: &impl HasPermissions,
        check: impl AsyncFnOnce(&Role) -> laravel::Result<()>,
    ) -> laravel::Result<()> {
        self.delete_for(Actor::of(by), check).await
    }

    pub(crate) async fn delete_for(
        mut self,
        actor: Actor,
        check: impl AsyncFnOnce(&Role) -> laravel::Result<()>,
    ) -> laravel::Result<()> {
        ensure_not_system(&self)?;

        db::transaction(async |_| {
            self.lock_for_change().await?;
            check(&self).await?;

            Box::pin(self.delete_from(actor)).await
        })
        .await
    }

    /// [`delete_as`](Self::delete_as) for a caller that has locked the role's row, in the transaction this runs in.
    pub(crate) async fn delete_from(self, actor: Actor) -> laravel::Result<()> {
        ensure_not_system(&self)?;
        let kept = laravel::resolve::<KeptForSelf>().await?;

        undone_whole(async {
            let (permissions, switched_off) = self.granted_and_switched_off().await?;
            ensure_may_take_for(actor, &permissions).await?;
            ensure_may_take_switched_off_for(actor, &switched_off).await?;
            let deleted = RoleDeleted {
                role_id: self.id,
                role: RoleState::new(&self.name, permissions),
            };
            lock_role_changes().await?;
            let held = kept.held_for(actor).await?;

            self.delete().await?;
            holdings::forget_everyone().await;

            kept.ensure_still_held_for(actor, &held).await?;
            deleted.dispatch().await
        })
        .await
    }

    /// Give the role a permission, and so everyone who holds the role. Granting twice keeps one entry.
    ///
    /// Runs under the lock of the role's row, as every change of a role does: a change at the same time waits for it.
    /// Change one role in a transaction of your own, not several: two transactions that change the same roles in a
    /// different order wait for each other in a circle until the database ends one of them.
    ///
    /// # Errors
    ///
    /// Aborts with `404` when the role was deleted; fails when the database can't be written.
    pub async fn grant(&self, permission: &Permission) -> laravel::Result<()> {
        let mut role = self.clone();
        db::transaction(async |_| {
            role.lock_for_change().await?;
            let before = role.permissions().await?;
            RolePermission::first_or_create(
                RolePermission::role_id.eq(self.id) & RolePermission::permission.eq(permission.name()),
                create!(RolePermission {
                    role_id: self.id,
                    permission: permission.name(),
                }),
            )
            .await?;

            let after = before.iter().copied().chain([*permission]).collect();
            role.updated(RoleState::new(&role.name, before), after).await
        })
        .await?;

        holdings::forget_everyone().await;

        Ok(())
    }

    /// Take a permission from the role, and so from everyone who holds it only through this role.
    ///
    /// Runs under the lock of the role's row, as [`grant`](Self::grant) does: change one role in a transaction of your
    /// own, not several.
    ///
    /// # Errors
    ///
    /// Aborts with `404` when the role was deleted; fails when the database can't be written.
    pub async fn revoke(&self, permission: &Permission) -> laravel::Result<()> {
        let mut role = self.clone();
        db::transaction(async |_| {
            role.lock_for_change().await?;
            let before = role.permissions().await?;
            RolePermission::query()
                .filter(RolePermission::role_id.eq(self.id) & RolePermission::permission.eq(permission.name()))
                .delete()
                .await?;

            let after = before.iter().copied().filter(|held| held != permission).collect();
            role.updated(RoleState::new(&role.name, before), after).await
        })
        .await?;

        holdings::forget_everyone().await;

        Ok(())
    }

    /// Replace the role's permissions with exactly these, all or nothing. Those of a
    /// [switched-off](Catalog::switched_off) group stay stored.
    ///
    /// Runs under the lock of the role's row, as [`grant`](Self::grant) does: change one role in a transaction of your
    /// own, not several.
    ///
    /// # Errors
    ///
    /// Aborts with `404` when the role was deleted; fails when the database can't be written. The role then keeps its
    /// previous permissions.
    pub async fn sync_permissions(&self, permissions: &[Permission]) -> laravel::Result<()> {
        let mut role = self.clone();
        db::transaction(async |_| {
            role.lock_for_change().await?;
            let before = RoleState::new(&role.name, role.permissions().await?);
            role.store_permissions(&before.permissions, permissions).await?;
            role.updated(before, permissions.to_vec()).await
        })
        .await
    }

    /// Stores `after` in place of `before`, what the role granted, in the caller's transaction: one statement removes
    /// what it no longer grants, with any name no module declares any more, and one adds what is new. Those of
    /// switched-off groups stay. Tells nobody: the caller dispatches what the whole change was.
    async fn store_permissions(&self, before: &[Permission], after: &[Permission]) -> laravel::Result<()> {
        let before: BTreeSet<Permission> = before.iter().copied().collect();
        let after: BTreeSet<Permission> = after.iter().copied().collect();
        let names: BTreeSet<&str> = after.iter().map(Permission::name).collect();
        let mut stays = laravel::resolve::<Catalog>().await?.kept_beside(&names);
        stays.extend(after.intersection(&before).map(Permission::name));

        RolePermission::query()
            .filter(RolePermission::role_id.eq(self.id) & RolePermission::permission.is_not_in(stays))
            .delete()
            .await?;

        let added: Vec<_> = after
            .difference(&before)
            .map(|permission| {
                row!(RolePermission {
                    role_id: self.id,
                    permission: permission.name(),
                })
            })
            .collect();
        if !added.is_empty() {
            RolePermission::insert(added).await?;
        }

        if before != after {
            holdings::forget_everyone().await;
        }

        Ok(())
    }

    /// Dispatches [`RoleUpdated`] when the role, `before` as it was, now differs: by its name, or by granting `after`.
    async fn updated(&self, before: RoleState, after: Vec<Permission>) -> laravel::Result<()> {
        let after = RoleState::new(&self.name, after);
        if before == after {
            return Ok(());
        }

        RoleUpdated {
            role_id: self.id,
            before,
            after,
        }
        .dispatch()
        .await
    }

    /// The roles of each of the holders with these ids in `tables`, by the holder's key, each list sorted by name; a
    /// holder without roles has no entry. Two queries however many holders, for a list of holders with their roles.
    ///
    /// A page that loads every role anyway, such as to filter by, takes [`ids_of_holders`](Self::ids_of_holders)
    /// instead and reads the roles once.
    ///
    /// # Errors
    ///
    /// Fails when the database can't be read.
    pub async fn of_holders(tables: HolderTables, ids: &[i64]) -> laravel::Result<HashMap<i64, Vec<Self>>> {
        let role_ids = Self::ids_of_holders(tables, ids).await?;
        let roles = Self::query()
            .filter(Self::id.is_in(role_ids.values().flatten().copied().collect::<Vec<_>>()))
            .order_by(Self::name)
            .get()
            .await?;

        Ok(role_ids
            .into_iter()
            .map(|(holder, held)| {
                let held = roles.iter().filter(|role| held.contains(&role.id)).cloned().collect();
                (holder, held)
            })
            .collect())
    }

    /// The ids of the roles of each of the holders with these ids in `tables`, by the holder's key; a holder without
    /// roles has no entry. One query however many holders, which reads no role: a page that loads every role anyway
    /// finds them there.
    ///
    /// ```no_run
    /// # use laravel_rust_permissions::{HolderTables, Role};
    /// # async fn example(user_ids: &[i64]) -> laravel::Result<()> {
    /// let roles = Role::query().order_by(Role::name).get().await?;
    /// let held = Role::ids_of_holders(HolderTables::USERS, user_ids).await?;
    ///
    /// for id in user_ids {
    ///     let ids = held.get(id).map(Vec::as_slice).unwrap_or_default();
    ///     let names: Vec<&str> = roles
    ///         .iter()
    ///         .filter(|role| ids.contains(&role.id))
    ///         .map(|role| role.name.as_str())
    ///         .collect();
    /// }
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// # Errors
    ///
    /// Fails when the database can't be read.
    pub async fn ids_of_holders(tables: HolderTables, ids: &[i64]) -> laravel::Result<HashMap<i64, Vec<i64>>> {
        let held: Vec<(i64, i64)> = db::table(tables.roles)
            .select([tables.key, "role_id"])
            .filter(col(tables.key).is_in(ids.to_vec()))
            .get()
            .await?;

        let mut by_holder: HashMap<i64, Vec<i64>> = HashMap::new();
        for (holder, role_id) in held {
            by_holder.entry(holder).or_default().push(role_id);
        }

        Ok(by_holder)
    }

    /// Holds the rows of the roles with these ids until the transaction ends, before they are given: changing or
    /// deleting one of them meanwhile waits, as [`lock_for_change`](Self::lock_for_change) locks the row for update,
    /// and one that came first is read once it commits.
    ///
    /// Fails on `roles` with [`UNKNOWN_ROLE`] when one of them was deleted since it was loaded, before giving it
    /// would fail on the holder table's foreign key.
    pub(crate) async fn hold_for_giving(ids: impl IntoIterator<Item = i64>) -> laravel::Result<()> {
        let ids: BTreeSet<i64> = ids.into_iter().collect();
        if ids.is_empty() {
            return Ok(());
        }

        // A column in no index: reading only `id`, MySQL may answer from the index on `name`, which holds `id` too, and
        // lock only that index, leaving the row free to change. For update would make all who give a role wait in turn.
        let held = db::table("roles")
            .filter(col("id").is_in(ids.iter().copied().collect::<Vec<_>>()))
            .shared_lock()
            .pluck::<bool>("is_system")
            .await?;
        if held.len() < ids.len() {
            invalid!(roles => lang::get!(UNKNOWN_ROLE));
        }

        Ok(())
    }

    /// Locks the role's row until the transaction ends, so whether anyone holds it stays true while it changes:
    /// giving someone the role checks that row for the foreign key of their holder table and so waits, and a giving
    /// that came first is counted once it commits. The row comes first, the holder tables after it, in every
    /// transaction that does both, so none of them waits on another in a circle. Locking the role's rows in the holder
    /// tables wouldn't do, as a new holder's row isn't there yet to lock.
    ///
    /// Changing or deleting a role takes it before the [lock of role changes](lock_role_changes), whether a route or
    /// the application's own code does it: one order everywhere, so two of them never wait on each other in a circle.
    ///
    /// Reads the role's name with it, which someone may have changed since the role was loaded, so that what the
    /// change tells has it right.
    ///
    /// Aborts with `404` when the row is gone: the role was deleted while the change waited for the lock.
    pub(crate) async fn lock_for_change(&mut self) -> laravel::Result<()> {
        self.name = db::table("roles")
            .filter(col("id").eq(self.id))
            .lock_for_update()
            .pluck::<String>("name")
            .await?
            .into_iter()
            .next()
            .or_abort(404)?;

        Ok(())
    }

    /// Whether anyone holds the role: a user, or a holder of a kind the application named with
    /// [`other_holders`](crate::PermissionsServiceProvider::other_holders).
    pub(crate) async fn is_held(&self) -> laravel::Result<bool> {
        for tables in laravel::resolve::<HolderKinds>().await?.tables() {
            if db::table(tables.roles)
                .filter(col("role_id").eq(self.id))
                .exists()
                .await?
            {
                return Ok(true);
            }
        }

        Ok(false)
    }

    /// Whether saving `input` over the permissions the role grants now, `before`, changes what its holders may do:
    /// someone holds it, and its permissions change.
    pub(crate) async fn changes_access(&self, input: &RoleInput, before: &[Permission]) -> laravel::Result<bool> {
        if self.is_system {
            return Ok(false);
        }

        let after: BTreeSet<Permission> = granted(&input.permissions).await?.into_iter().collect();
        if after == before.iter().copied().collect() {
            return Ok(false);
        }

        self.is_held().await
    }

    /// What the role stores, read at once: the permissions it grants, as [`permissions`](Self::permissions) says, and
    /// those of [switched-off](Catalog::switched_off) groups, which grant nothing now and again once their group is
    /// on; each sorted by name. A system role will grant every one of them.
    pub(crate) async fn granted_and_switched_off(&self) -> laravel::Result<(Vec<Permission>, Vec<Permission>)> {
        let catalog = laravel::resolve::<Catalog>().await?;
        if self.is_system {
            let mut granted: Vec<Permission> = catalog.all().collect();
            let mut switched_off: Vec<Permission> = catalog.all_switched_off().collect();
            granted.sort_unstable();
            switched_off.sort_unstable();
            return Ok((granted, switched_off));
        }

        let stored = self.stored_names().await?;
        let names = || stored.iter().map(String::as_str);

        Ok((
            catalog.declared(names()).into_iter().collect(),
            catalog.switched_off_among(names()).into_iter().collect(),
        ))
    }

    /// The permissions the role grants, sorted by name: the whole [`Catalog`] for a [system role](Self::is_system),
    /// else those stored for it that the application declares. A permission no module declares any more grants
    /// nothing and isn't among them.
    ///
    /// # Errors
    ///
    /// Fails when the database can't be read.
    pub async fn permissions(&self) -> laravel::Result<Vec<Permission>> {
        let catalog = laravel::resolve::<Catalog>().await?;
        if self.is_system {
            let mut everything: Vec<Permission> = catalog.all().collect();
            everything.sort_unstable();
            return Ok(everything);
        }

        let names = self.stored_names().await?;

        Ok(catalog.declared(names.iter().map(String::as_str)).into_iter().collect())
    }

    async fn stored_names(&self) -> laravel::Result<Vec<String>> {
        RolePermission::query()
            .filter(RolePermission::role_id.eq(self.id))
            .pluck(RolePermission::permission)
            .await
    }
}

async fn granted(names: &[String]) -> laravel::Result<Vec<Permission>> {
    laravel::resolve::<Catalog>().await?.permissions(names)
}

/// The permissions read inside a transaction that was rolled back are gone with it, so later checks in
/// the same request read them again.
async fn undone_whole(change: impl Future<Output = laravel::Result<()>>) -> laravel::Result<()> {
    let result = change.await;
    if result.is_err() {
        holdings::forget_everyone().await;
    }

    result
}

fn ensure_not_system(role: &Role) -> laravel::Result<()> {
    if role.is_system {
        invalid!(role => lang::get!(SYSTEM_ROLE_LOCKED));
    }

    Ok(())
}

/// The key of the lock [`lock_role_changes`] takes: "rolename" in ASCII, which an application's own locks are
/// unlikely to use.
const ROLE_CHANGES_LOCK: i64 = 0x726f_6c65_6e61_6d65;

/// Holds the roles' names and what their changes leave the person making them until the transaction ends: of two
/// roles saved or deleted at the same moment the second waits, then reads the first one's name, and what the person
/// still holds once the first took its share. So two roles can't take names that look the same, and deleting two
/// roles at once can't take a [kept permission](crate::PermissionsServiceProvider::keep_for_self) that each alone
/// leaves.
///
/// On PostgreSQL a transaction-level advisory lock. SQLite writes one transaction at a time, and one that read before
/// another's commit fails instead of writing. MySQL and MariaDB have no lock that ends with the transaction, so there
/// two changes at the same moment may still do both.
async fn lock_role_changes() -> laravel::Result<()> {
    if db::default_connection()?.driver() == Driver::Postgres {
        db::query!("SELECT pg_advisory_xact_lock({ROLE_CHANGES_LOCK})")
            .statement()
            .await?;
    }

    Ok(())
}

/// Fails on `name` with [`NAME_TAKEN`] when another role's name looks the same: when both have the same skeleton,
/// as Unicode Technical Standard #39 defines it for confusable strings, and the same spaces as a page shows them.
/// Equal names have the same skeleton too.
///
/// The skeletons are compared here, never stored, as the standard asks to compute stored ones again with every new
/// version of its data. Roles are few, so reading every name costs little.
async fn ensure_name_free(name: &str, except: Option<i64>) -> laravel::Result<()> {
    let mut others = Role::query();
    if let Some(id) = except {
        others = others.filter(Role::id.ne(id));
    }

    let looks = looks_like(name);
    let names: Vec<String> = others.pluck(Role::name).await?;
    if names.iter().any(|other| looks_like(other) == looks) {
        invalid!(name => lang::get!(NAME_TAKEN));
    }

    Ok(())
}

/// The skeleton of `name`, with its spaces as a page shows them: none at either end, one between words.
fn looks_like(name: &str) -> String {
    let skeleton: String = skeleton(name).collect();

    skeleton.split_whitespace().collect::<Vec<_>>().join(" ")
}
