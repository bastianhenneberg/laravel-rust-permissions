use std::collections::BTreeSet;

use laravel::auth::Authenticatable;
use laravel::db::{self, Driver, Values, col};

use crate::events::{AccessChanged, DirectPermissionsChanged, RolesChanged};
use crate::{Catalog, Permission, Role, holdings};

/// Where a kind of holder keeps its roles and its direct permissions: two tables keyed by the holder.
///
/// Users keep theirs in `user_roles` and `user_permissions`. Another kind of holder, such as a service account,
/// brings its own two tables with a foreign key to it, so deleting the holder deletes its entries too. On MySQL and
/// MariaDB two changes of such a holder at the same moment aren't held apart, as these tables don't name its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct HolderTables {
    /// The table pairing the holder with roles: `key` and `role_id`, a foreign key to `roles`. Changing a role
    /// relies on that key to make someone given the role meanwhile wait.
    pub roles: &'static str,
    /// The table of permissions given directly: `key` and `permission`.
    pub permissions: &'static str,
    /// The column holding the holder's key in both tables.
    pub key: &'static str,
}

impl HolderTables {
    /// The tables of the application's users.
    pub const USERS: Self = Self {
        roles: "user_roles",
        permissions: "user_permissions",
        key: "user_id",
    };
}

/// The tables of every kind of holder the application has: its users, and those it named with
/// [`other_holders`](crate::PermissionsServiceProvider::other_holders).
#[derive(Clone, Debug)]
pub(crate) struct HolderKinds(Vec<HolderTables>);

impl Default for HolderKinds {
    fn default() -> Self {
        Self(vec![HolderTables::USERS])
    }
}

impl HolderKinds {
    pub(crate) fn add(&mut self, tables: impl IntoIterator<Item = HolderTables>) {
        for tables in tables {
            if !self.0.contains(&tables) {
                self.0.push(tables);
            }
        }
    }

    pub(crate) fn tables(&self) -> &[HolderTables] {
        &self.0
    }
}

/// Implemented by whoever holds roles and permissions: the application's user model, and any other kind of holder
/// with its own [`HolderTables`].
///
/// Every method that reads remembers the holder's permissions for the rest of the request, and every method that
/// writes forgets them again, so a change is seen right away. Reading methods fail when the database can't be read,
/// writing methods when it can't be written.
pub trait HasPermissions: Sync {
    /// Where the holder keeps its roles and permissions. Users' tables unless said otherwise.
    fn holder_tables(&self) -> HolderTables {
        HolderTables::USERS
    }

    /// The holder's key, as its tables store it.
    fn permission_holder_id(&self) -> i64;

    /// A super admin holds every permission, whatever their roles say.
    fn is_super_admin(&self) -> bool {
        false
    }

    /// Whether the holder holds the permission.
    fn has_permission(&self, permission: &Permission) -> impl Future<Output = laravel::Result<bool>> + Send {
        self.has_any_permission(std::slice::from_ref(permission))
    }

    /// Whether the holder holds at least one of the permissions.
    fn has_any_permission(&self, permissions: &[Permission]) -> impl Future<Output = laravel::Result<bool>> + Send {
        async move {
            if self.is_super_admin() {
                return Ok(true);
            }

            let held = holdings::of(holdings::key(self)).await?;

            Ok(permissions.iter().any(|permission| held.granted.contains(permission)))
        }
    }

    /// Whether the holder holds every one of the permissions.
    fn has_all_permissions(&self, permissions: &[Permission]) -> impl Future<Output = laravel::Result<bool>> + Send {
        async move {
            if self.is_super_admin() {
                return Ok(true);
            }

            let held = holdings::of(holdings::key(self)).await?;

            Ok(permissions.iter().all(|permission| held.granted.contains(permission)))
        }
    }

    /// Every permission the holder holds, through roles and directly, sorted by name. A super admin's own entries
    /// only. A permission the application no longer declares grants nothing and isn't among them.
    fn permissions(&self) -> impl Future<Output = laravel::Result<BTreeSet<Permission>>> + Send {
        async move { Ok(holdings::of(holdings::key(self)).await?.granted.clone()) }
    }

    /// The permissions given to the holder directly, without those of their roles, sorted by name. As
    /// [`permissions`](Self::permissions), only those the application declares.
    fn direct_permissions(&self) -> impl Future<Output = laravel::Result<BTreeSet<Permission>>> + Send {
        async move {
            let names = direct_permission_names(self).await?;

            Ok(laravel::resolve::<Catalog>()
                .await?
                .declared(names.iter().map(String::as_str)))
        }
    }

    /// The holder's roles, sorted by name.
    fn roles(&self) -> impl Future<Output = laravel::Result<Vec<Role>>> + Send {
        async move {
            let tables = self.holder_tables();
            let roles = db::table(tables.roles)
                .select(["role_id"])
                .filter(col(tables.key).eq(self.permission_holder_id()));

            Role::query()
                .filter(Role::id.is_in(roles))
                .order_by(Role::name)
                .get()
                .await
        }
    }

    /// Give the holder a role. Assigning twice keeps one entry.
    ///
    /// Holds the role's row first, as [`sync_roles`](Self::sync_roles) does, so that changing the role meanwhile
    /// waits. Fails on `roles` with [`UNKNOWN_ROLE`](crate::UNKNOWN_ROLE) when the role was deleted since it was
    /// loaded.
    ///
    /// On MySQL and MariaDB it may fail on a deadlock when your transaction already changed or locked the user's row,
    /// another gives the same user this role and a third changes the role, all at the same moment: the failed one
    /// changes nothing, and [`db::transaction_with_attempts`] repeats it.
    fn assign_role(&self, role: &Role) -> impl Future<Output = laravel::Result<()>> + Send {
        async move {
            let tables = self.holder_tables();
            let id = self.permission_holder_id();

            db::transaction(async |_| {
                Role::hold_for_giving([role.id]).await?;
                lock_holder(tables, id).await?;
                let before = role_names(self).await?;
                db::table(tables.roles)
                    .insert_or_ignore(Values::new().set(tables.key, id).set("role_id", role.id))
                    .await?;
                roles_changed(self, before).await
            })
            .await?;
            holdings::forget(holdings::key(self)).await;

            Ok(())
        }
    }

    /// Take a role from the holder.
    fn remove_role(&self, role: &Role) -> impl Future<Output = laravel::Result<()>> + Send {
        async move {
            let tables = self.holder_tables();
            let id = self.permission_holder_id();

            db::transaction(async |_| {
                lock_holder(tables, id).await?;
                let before = role_names(self).await?;
                db::table(tables.roles)
                    .filter(col(tables.key).eq(id) & col("role_id").eq(role.id))
                    .delete()
                    .await?;
                roles_changed(self, before).await
            })
            .await?;
            holdings::forget(holdings::key(self)).await;

            Ok(())
        }
    }

    /// Replace the holder's roles with exactly these, all or nothing.
    ///
    /// Holds the rows of these roles until the transaction ends, before it touches the holder's own: changing or
    /// deleting one of them meanwhile waits, and the role pages see the new holder when they ask whether anyone holds
    /// it.
    ///
    /// On MySQL and MariaDB, syncs of different holders without any entry yet may fail on a deadlock when they run at
    /// the same moment, and so may one whose transaction already changed or locked the user's row while others give
    /// them one of these roles and change it (see [`assign_role`](Self::assign_role)): the failed one changes nothing,
    /// and [`db::transaction_with_attempts`] repeats it.
    fn sync_roles(&self, roles: &[Role]) -> impl Future<Output = laravel::Result<()>> + Send {
        async move {
            let tables = self.holder_tables();
            let id = self.permission_holder_id();
            let role_ids: BTreeSet<i64> = roles.iter().map(|role| role.id).collect();

            db::transaction(async |_| {
                Role::hold_for_giving(role_ids.iter().copied()).await?;
                lock_holder(tables, id).await?;
                let before = role_names(self).await?;
                replace_roles(tables, id, &role_ids).await?;
                roles_changed(self, before).await
            })
            .await?;
            holdings::forget(holdings::key(self)).await;

            Ok(())
        }
    }

    /// Give the holder a permission directly, besides their roles. Giving twice keeps one entry.
    fn give_permission(&self, permission: &Permission) -> impl Future<Output = laravel::Result<()>> + Send {
        async move {
            let tables = self.holder_tables();
            let id = self.permission_holder_id();

            db::transaction(async |_| {
                lock_holder(tables, id).await?;
                let before = self.direct_permissions().await?;
                db::table(tables.permissions)
                    .insert_or_ignore(Values::new().set(tables.key, id).set("permission", permission.name()))
                    .await?;
                direct_permissions_changed(self, before).await
            })
            .await?;
            holdings::forget(holdings::key(self)).await;

            Ok(())
        }
    }

    /// Take a directly given permission from the holder. Their roles stay untouched.
    fn revoke_permission(&self, permission: &Permission) -> impl Future<Output = laravel::Result<()>> + Send {
        async move {
            let tables = self.holder_tables();
            let id = self.permission_holder_id();

            db::transaction(async |_| {
                lock_holder(tables, id).await?;
                let before = self.direct_permissions().await?;
                db::table(tables.permissions)
                    .filter(col(tables.key).eq(id) & col("permission").eq(permission.name()))
                    .delete()
                    .await?;
                direct_permissions_changed(self, before).await
            })
            .await?;
            holdings::forget(holdings::key(self)).await;

            Ok(())
        }
    }

    /// Replace the holder's direct permissions with exactly these, all or nothing. Those of a
    /// [switched-off](crate::Catalog::switched_off) group stay stored.
    ///
    /// On MySQL and MariaDB, syncs of different holders without any entry yet may fail on a deadlock when they run at
    /// the same moment: the failed one changes nothing, and [`db::transaction_with_attempts`] repeats it.
    fn sync_permissions(&self, permissions: &[Permission]) -> impl Future<Output = laravel::Result<()>> + Send {
        async move {
            let tables = self.holder_tables();
            let id = self.permission_holder_id();
            let names: BTreeSet<&str> = permissions.iter().map(Permission::name).collect();
            let kept = laravel::resolve::<Catalog>().await?.kept_beside(&names);

            db::transaction(async |_| {
                lock_holder(tables, id).await?;
                let before = self.direct_permissions().await?;
                replace_permissions(tables, id, &names, kept).await?;
                direct_permissions_changed(self, before).await
            })
            .await?;
            holdings::forget(holdings::key(self)).await;

            Ok(())
        }
    }

    /// Replace the holder's roles and direct permissions with exactly these, all or nothing, as
    /// [`sync_roles`](Self::sync_roles) and [`sync_permissions`](Self::sync_permissions) do, in one transaction that
    /// dispatches one [`AccessChanged`](crate::events::AccessChanged) with both changes, rather than one event each.
    /// Take it where one decision sets both, such as a form with roles and permissions, so that what follows a change
    /// of someone's access runs once.
    ///
    /// Holds the rows of these roles, then the holder, in the order [`ensure_may_grant_to`](crate::ensure_may_grant_to)
    /// holds them, so call that first in the same transaction. Fails on `roles` with
    /// [`UNKNOWN_ROLE`](crate::UNKNOWN_ROLE) when one of them was deleted since it was loaded; then nothing changes.
    /// What [`sync_roles`](Self::sync_roles) says of deadlocks on MySQL and MariaDB holds here too.
    fn sync_access(
        &self,
        roles: &[Role],
        permissions: &[Permission],
    ) -> impl Future<Output = laravel::Result<()>> + Send {
        async move {
            let tables = self.holder_tables();
            let id = self.permission_holder_id();
            let role_ids: BTreeSet<i64> = roles.iter().map(|role| role.id).collect();
            let names: BTreeSet<&str> = permissions.iter().map(Permission::name).collect();
            let kept = laravel::resolve::<Catalog>().await?.kept_beside(&names);

            db::transaction(async |_| {
                Role::hold_for_giving(role_ids.iter().copied()).await?;
                lock_holder(tables, id).await?;
                let roles_before = role_names(self).await?;
                let permissions_before = self.direct_permissions().await?;
                replace_roles(tables, id, &role_ids).await?;
                replace_permissions(tables, id, &names, kept).await?;
                access_changed(self, roles_before, permissions_before).await
            })
            .await?;
            holdings::forget(holdings::key(self)).await;

            Ok(())
        }
    }
}

/// The application's user, whom the role routes ask whether they may manage roles. Mounting
/// [`routes`](crate::routes) needs it, so the application always answers who may.
///
/// ```no_run
/// # include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/holder.rs"));
/// # pub const MANAGE_ROLES: laravel_rust_permissions::Permission =
/// #     laravel_rust_permissions::Permission::new(
/// #         "admin.roles.manage",
/// #         laravel_rust_permissions::text!("Manage roles"),
/// #     );
/// # use laravel_rust_permissions::{HasPermissions, RoleManager};
/// impl RoleManager for User {
///     async fn may_manage_roles(&self) -> laravel::Result<bool> {
///         self.has_permission(&MANAGE_ROLES).await
///     }
/// }
/// # fn main() {}
/// ```
///
/// ```
/// # use laravel::auth::Authenticatable;
/// # use laravel::routing::Router;
/// use laravel_rust_permissions::{HasPermissions, RoleManager};
///
/// # #[derive(Clone)]
/// struct User;
/// # impl Authenticatable for User {
/// #     type Id = i64;
/// #     fn auth_id(&self) -> i64 { 1 }
/// #     fn auth_password(&self) -> Option<&laravel::hash::PasswordHash> { None }
/// #     fn remember_token(&self) -> Option<&str> { None }
/// # }
///
/// impl HasPermissions for User {
///     fn permission_holder_id(&self) -> i64 {
///         1
///     }
/// }
///
/// impl RoleManager for User {
///     async fn may_manage_roles(&self) -> laravel::Result<bool> {
///         Ok(false)
///     }
/// }
///
/// fn administration(route: &mut Router) {
///     route.prefix("/admin").group(laravel_rust_permissions::routes::<User>);
/// }
/// ```
///
/// Without the answer, the routes can't be mounted:
///
/// ```compile_fail,E0277
/// # use laravel::auth::Authenticatable;
/// # use laravel::routing::Router;
/// use laravel_rust_permissions::HasPermissions;
///
/// # #[derive(Clone)]
/// struct User;
/// # impl Authenticatable for User {
/// #     type Id = i64;
/// #     fn auth_id(&self) -> i64 { 1 }
/// #     fn auth_password(&self) -> Option<&laravel::hash::PasswordHash> { None }
/// #     fn remember_token(&self) -> Option<&str> { None }
/// # }
///
/// impl HasPermissions for User {
///     fn permission_holder_id(&self) -> i64 {
///         1
///     }
/// }
///
/// fn administration(route: &mut Router) {
///     route.prefix("/admin").group(laravel_rust_permissions::routes::<User>);
/// }
/// ```
pub trait RoleManager: HasPermissions + Authenticatable + Send + 'static {
    /// Whether they may list, create, change and delete roles. Asked before every role route reads its input, so
    /// losing it takes effect at once; to someone who may not, the routes answer `404`. What they may grant within a
    /// role is still bound by what they hold.
    fn may_manage_roles(&self) -> impl Future<Output = laravel::Result<bool>> + Send;
}

/// The names of the permissions given to `holder` directly, as stored: declared, switched off or no longer declared.
pub(crate) async fn direct_permission_names<H: HasPermissions + ?Sized>(holder: &H) -> laravel::Result<Vec<String>> {
    let tables = holder.holder_tables();

    db::table(tables.permissions)
        .select(["permission"])
        .filter(col(tables.key).eq(holder.permission_holder_id()))
        .pluck("permission")
        .await
}

/// The first key of every holder's advisory lock on PostgreSQL: "perm" in ASCII, which no other lock of the
/// package uses.
const HOLDER_LOCKS: i32 = 0x7065_726d;

/// Holds the holder until the transaction ends, before anything reads their entries: of two changes of one holder's
/// roles or permissions at the same moment, the second waits, then reads and replaces what the first wrote. Without
/// it, two syncs that give the same entry would both insert it, and the second would fail on the table's unique index,
/// or on MariaDB on the rows that changed since it read them.
///
/// On PostgreSQL a transaction-level advisory lock, as locking the holder's rows wouldn't hold back an insert. It takes
/// the form with two keys, which PostgreSQL keeps apart from the single keys that role changes and other packages
/// lock: [`HOLDER_LOCKS`] and a hash of the holder's table of roles and their key, so two holders rarely share one, and
/// then one merely waits.
///
/// On MySQL and MariaDB a user's row in `users`, locked for update by its primary key: it is there before their first
/// entry, and its lock holds back no other row, not even the gap where another user's entries go. No change of a
/// role locks it, and it is no row of the holder tables, so the order [`Role::lock_for_change`] keeps, role rows before
/// holder tables, still holds. Another kind of holder names only its two tables, not its own, so changes of one of
/// them aren't held apart there, as before: two at the very same moment may fail. A user whose row is gone, such as
/// one deleted while the change waited for it, answers `404`, and the change writes nothing.
///
/// One case can still deadlock there: the application's own transaction has already changed or locked the user's row
/// and then gives them a role, while another gives the same user that role and a third changes the role. The database
/// aborts one of the three; nothing of it is written, and [`db::transaction_with_attempts`] repeats it.
///
/// SQLite writes one transaction at a time.
pub(crate) async fn lock_holder(tables: HolderTables, id: i64) -> laravel::Result<()> {
    match db::default_connection()?.driver() {
        Driver::Postgres => {
            let lock = format!("{}:{id}", tables.roles);
            db::query!("SELECT pg_advisory_xact_lock({HOLDER_LOCKS}, hashtext({lock}::text))")
                .statement()
                .await?;
        }
        Driver::Sqlite => {}
        _ if tables == HolderTables::USERS => {
            let held = db::table("users")
                .filter(col("id").eq(id))
                .lock_for_update()
                .pluck::<i64>("id")
                .await?;
            if held.is_empty() {
                return Err(laravel::abort(404));
            }
        }
        _ => {}
    }

    Ok(())
}

/// Gives the holder `id` exactly the roles `role_ids`.
async fn replace_roles(tables: HolderTables, id: i64, role_ids: &BTreeSet<i64>) -> laravel::Result<()> {
    db::table(tables.roles).filter(col(tables.key).eq(id)).delete().await?;
    if !role_ids.is_empty() {
        let rows: Vec<Values> = role_ids
            .iter()
            .map(|&role_id| Values::new().set(tables.key, id).set("role_id", role_id))
            .collect();
        db::table(tables.roles).insert(rows).await?;
    }
    Ok(())
}

/// Gives the holder `id` exactly the permissions `names` directly, keeping those of switched-off groups, `kept`.
async fn replace_permissions(
    tables: HolderTables,
    id: i64,
    names: &BTreeSet<&str>,
    kept: Vec<&'static str>,
) -> laravel::Result<()> {
    db::table(tables.permissions)
        .filter(col(tables.key).eq(id) & col("permission").is_not_in(kept))
        .delete()
        .await?;
    if !names.is_empty() {
        let rows: Vec<Values> = names
            .iter()
            .map(|&name| Values::new().set(tables.key, id).set("permission", name))
            .collect();
        db::table(tables.permissions).insert(rows).await?;
    }
    Ok(())
}

/// The names of the roles `holder` holds, sorted.
async fn role_names<H: HasPermissions + ?Sized>(holder: &H) -> laravel::Result<Vec<String>> {
    Ok(holder.roles().await?.into_iter().map(|role| role.name).collect())
}

/// Dispatches [`RolesChanged`] when `holder`'s roles, `before` as they were, differ now.
async fn roles_changed<H: HasPermissions + ?Sized>(holder: &H, before: Vec<String>) -> laravel::Result<()> {
    let after = role_names(holder).await?;
    if before == after {
        return Ok(());
    }

    RolesChanged {
        holder: holder.holder_tables(),
        holder_id: holder.permission_holder_id(),
        before,
        after,
    }
    .dispatch()
    .await
}

/// Dispatches [`AccessChanged`] when `holder`'s roles or direct permissions, as they were, differ now.
async fn access_changed<H: HasPermissions + ?Sized>(
    holder: &H,
    roles_before: Vec<String>,
    permissions_before: BTreeSet<Permission>,
) -> laravel::Result<()> {
    let roles_after = role_names(holder).await?;
    let permissions_after = holder.direct_permissions().await?;
    if roles_before == roles_after && permissions_before == permissions_after {
        return Ok(());
    }

    AccessChanged {
        holder: holder.holder_tables(),
        holder_id: holder.permission_holder_id(),
        roles_before,
        roles_after,
        permissions_before: permissions_before.into_iter().collect(),
        permissions_after: permissions_after.into_iter().collect(),
    }
    .dispatch()
    .await
}

/// Dispatches [`DirectPermissionsChanged`] when the permissions given to `holder` directly, `before` as they were,
/// differ now.
async fn direct_permissions_changed<H: HasPermissions + ?Sized>(
    holder: &H,
    before: BTreeSet<Permission>,
) -> laravel::Result<()> {
    let after = holder.direct_permissions().await?;
    if before == after {
        return Ok(());
    }

    DirectPermissionsChanged {
        holder: holder.holder_tables(),
        holder_id: holder.permission_holder_id(),
        before: before.into_iter().collect(),
        after: after.into_iter().collect(),
    }
    .dispatch()
    .await
}
