//! Nobody hands out more than they hold: neither to others nor, by giving themselves a role, to themselves. Nor
//! does anyone take away what they don't hold, or change an account that holds more than they do.

use std::collections::BTreeSet;

use laravel::lang;
use laravel::validation::invalid;

use crate::actor::Actor;
use crate::messages::{GRANT_EXCEEDS_OWN, TAKING_EXCEEDS_OWN};
use crate::role::RolePermission;
use crate::{Catalog, HasPermissions, HolderTables, Permission, Role, holdings};

/// Fails unless `by` holds every permission that `roles` and `permissions` grant.
///
/// Those of [switched-off](Catalog::switched_off) groups that the roles store count on both sides: they grant
/// nothing now, but again once their group is on, so only who holds them may give them.
///
/// A [system role](Role::is_system) grants the whole [`Catalog`]. Pass only what a change **adds**, so that keeping
/// what someone already has needs nothing more. A super admin holds everything and may grant anything.
///
/// The user pages and roles of this package check it; an application calls it wherever it assigns roles or
/// permissions, such as when it sets up an account. Call it in the transaction that gives them, before
/// [`sync_roles`](HasPermissions::sync_roles): it holds the rows of `roles` until that transaction ends, whoever gives
/// them, so none of them changes or disappears between the check and the giving.
///
/// # Errors
///
/// A validation error with [`GRANT_EXCEEDS_OWN`] on `roles` when a role grants more, otherwise on `permissions`;
/// with [`UNKNOWN_ROLE`](crate::UNKNOWN_ROLE) on `roles` when one of them was deleted since it was loaded; or when
/// the permissions can't be read.
pub async fn ensure_may_grant(
    by: &impl HasPermissions,
    roles: &[Role],
    permissions: &[Permission],
) -> laravel::Result<()> {
    Role::hold_for_giving(roles.iter().map(|role| role.id)).await?;

    ensure_may_grant_for(Actor::of(by), roles, permissions).await
}

/// As [`ensure_may_grant`], for a change of what `holder` holds: only the roles and permissions it doesn't hold yet
/// count, so keeping what it has needs nothing of `by`.
///
/// Giving yourself a role or permission you don't hold through another is so refused as well. Pass `roles` and
/// `permissions` as the change will set them; all of `roles` are held, those kept too, as `sync_roles` gives them
/// again. Then `holder` is held, as its changes hold it, before what it holds is read: a change of it at the same
/// moment comes before the check or after the giving, never between them.
///
/// `holder` is held also when `roles` and `permissions` are empty, such as for a change that takes everything away,
/// wherever the database holds it at all: on PostgreSQL every holder, on MySQL and MariaDB a user by their row, and
/// another kind of holder there not. Every change of a holder then holds it first, before it writes the holder's own
/// row: one that held the row first and the holder only in [`sync_roles`](HasPermissions::sync_roles) could wait for
/// another change in the opposite order, and PostgreSQL would abort one of the two as a deadlock. That costs one query
/// when there is nothing to give. An application saves it by not calling this for a change that leaves the holder's
/// roles and permissions as they are, rather than by calling it with empty lists.
///
/// # Errors
///
/// As [`ensure_may_grant`].
pub async fn ensure_may_grant_to(
    by: &impl HasPermissions,
    holder: &impl HasPermissions,
    roles: &[Role],
    permissions: &[Permission],
) -> laravel::Result<()> {
    Role::hold_for_giving(roles.iter().map(|role| role.id)).await?;
    crate::user::lock_holder(holder.holder_tables(), holder.permission_holder_id()).await?;
    // Nothing chosen, nothing to compare.
    let held_roles = if roles.is_empty() {
        Vec::new()
    } else {
        holder.roles().await?
    };
    let held_permissions = if permissions.is_empty() {
        BTreeSet::new()
    } else {
        holder.direct_permissions().await?
    };
    let added_roles: Vec<Role> = roles
        .iter()
        .filter(|role| !held_roles.iter().any(|held| held.id == role.id))
        .cloned()
        .collect();
    let added_permissions: Vec<Permission> = permissions
        .iter()
        .filter(|permission| !held_permissions.contains(*permission))
        .copied()
        .collect();

    ensure_may_grant_for(Actor::of(by), &added_roles, &added_permissions).await
}

/// Whether `a` and `b` are the same holder: of the same kind, with the same key. A user and a service account with
/// the same id are two.
pub fn is_same_holder(a: &impl HasPermissions, b: &impl HasPermissions) -> bool {
    holdings::key(a) == holdings::key(b)
}

pub(crate) async fn ensure_may_grant_for(
    actor: Actor,
    roles: &[Role],
    permissions: &[Permission],
) -> laravel::Result<()> {
    let Actor::Holder(key) = actor else {
        return Ok(());
    };
    if roles.is_empty() && permissions.is_empty() {
        return Ok(());
    }
    let held = &holdings::of(key).await?.with_switched_off;

    if !granted_by(roles).await?.is_subset(held) {
        invalid!(roles => lang::get!(GRANT_EXCEEDS_OWN));
    }
    if !permissions.iter().all(|permission| held.contains(permission)) {
        invalid!(permissions => lang::get!(GRANT_EXCEEDS_OWN));
    }

    Ok(())
}

/// Every permission these roles grant, now or once a switched-off group is on, in one query however many roles.
async fn granted_by(roles: &[Role]) -> laravel::Result<BTreeSet<Permission>> {
    if roles.is_empty() {
        return Ok(BTreeSet::new());
    }
    let catalog = laravel::resolve::<Catalog>().await?;
    if roles.iter().any(|role| role.is_system) {
        return Ok(catalog.all_with_switched_off().collect());
    }

    let names = RolePermission::query()
        .filter(RolePermission::role_id.is_in(roles.iter().map(|role| role.id).collect::<Vec<_>>()))
        .pluck(RolePermission::permission)
        .await?;

    Ok(catalog.declared_or_switched_off(names.iter().map(String::as_str)))
}

/// Whether `by` may change `account` at all, such as rename, deactivate or take roles from it: only when `account`
/// holds no permission of the [`Catalog`] that `by` doesn't, as [`held_beyond`] lists them.
///
/// So nobody weakens someone who holds more than they do. Everyone may change themselves; a super admin may change
/// anyone, and only a super admin changes one.
///
/// What a change adds still needs [`ensure_may_grant`].
///
/// # Errors
///
/// When the permissions can't be read.
pub async fn may_change(by: &impl HasPermissions, account: &impl HasPermissions) -> laravel::Result<bool> {
    if account.is_super_admin() && !by.is_super_admin() && !is_same_holder(by, account) {
        return Ok(false);
    }

    Ok(held_beyond(by, account).await?.is_empty())
}

/// Reads what each of the holders with these ids in `tables` holds in one query, for a page that asks
/// [`may_change`] or [`HasPermissions`] about many of them: for the rest of the request, asking costs nothing.
///
/// # Errors
///
/// When the permissions can't be read.
pub async fn read_permissions_of(tables: HolderTables, ids: &[i64]) -> laravel::Result<()> {
    holdings::remember(tables, ids).await
}

/// Forgets what the request remembers of the permissions `holder` holds, so the next question reads them again.
///
/// For a decision made under a lock: a permission may have been taken between the request's first question, such as
/// [`RequirePermission`](crate::RequirePermission)'s, and the moment the lock is held. Take the lock, call this, then
/// ask. Whether they are a [super admin](HasPermissions::is_super_admin) is `holder`'s own to say: for that, read them
/// again under the lock. The methods that give and take permissions forget by themselves.
///
/// ```no_run
/// # include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/holder.rs"));
/// # use laravel::db;
/// # use laravel_rust_permissions::{Permission, text};
/// # pub const VIEW_CONTACTS: Permission = Permission::new("crm.contacts.view", text!("View contacts"));
/// use laravel_rust_permissions::{HasPermissions, forget_permissions_of};
///
/// # async fn example(user: User) -> laravel::Result<()> {
/// db::transaction(async |_| {
///     // Lock what the decision is about first, then:
///     forget_permissions_of(&user).await;
///     if !user.has_permission(&VIEW_CONTACTS).await? {
///         return Err(laravel::abort(403));
///     }
///     Ok(())
/// })
/// .await?;
/// # Ok(())
/// # }
/// # fn main() {}
/// ```
pub async fn forget_permissions_of(holder: &impl HasPermissions) {
    holdings::forget(holdings::key(holder)).await;
}

/// The permissions of the [`Catalog`] that `account` holds and `by` doesn't, in the order the interface lists them: why
/// `by` may not [change](may_change) it.
///
/// Those of [switched-off](Catalog::switched_off) groups count as well, after the others: they grant nothing now,
/// but again once their group is on.
///
/// None when `by` is a super admin or `account` themselves. Read once per request for each, however often asked.
///
/// # Errors
///
/// When the permissions can't be read.
pub async fn held_beyond(by: &impl HasPermissions, account: &impl HasPermissions) -> laravel::Result<Vec<Permission>> {
    if by.is_super_admin() || is_same_holder(by, account) {
        return Ok(Vec::new());
    }

    let held = holdings::of(holdings::key(by)).await?;
    let theirs = holdings::of(holdings::key(account)).await?;
    let catalog = laravel::resolve::<Catalog>().await?;

    Ok(catalog
        .all_with_switched_off()
        .filter(|permission| {
            theirs.with_switched_off.contains(permission) && !held.with_switched_off.contains(permission)
        })
        .collect())
}

/// Fails on `permissions` with [`TAKING_EXCEEDS_OWN`] unless the actor holds every one of `taken`, now or once its
/// switched-off group is on.
pub(crate) async fn ensure_may_take_for(actor: Actor, taken: &[Permission]) -> laravel::Result<()> {
    if !not_held_by(actor, taken).await?.is_empty() {
        invalid!(permissions => lang::get!(TAKING_EXCEEDS_OWN));
    }

    Ok(())
}

/// Fails on `switched_off` with [`TAKING_EXCEEDS_OWN`] unless the actor holds every one of `taken`, permissions of
/// switched-off groups, once their group is on.
pub(crate) async fn ensure_may_take_switched_off_for(actor: Actor, taken: &[Permission]) -> laravel::Result<()> {
    if !not_held_by(actor, taken).await?.is_empty() {
        invalid!(switched_off => lang::get!(TAKING_EXCEEDS_OWN));
    }

    Ok(())
}

/// Those of `permissions` the actor doesn't hold, now or once their switched-off group is on: none for the operator
/// and a super admin.
pub(crate) async fn not_held_by(actor: Actor, permissions: &[Permission]) -> laravel::Result<Vec<Permission>> {
    let Actor::Holder(key) = actor else {
        return Ok(Vec::new());
    };
    if permissions.is_empty() {
        return Ok(Vec::new());
    }

    let held = holdings::of(key).await?;

    Ok(permissions
        .iter()
        .filter(|permission| !held.with_switched_off.contains(permission))
        .copied()
        .collect())
}
