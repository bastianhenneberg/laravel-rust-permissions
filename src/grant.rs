//! Nobody hands out more than they hold: neither to others nor, by giving themselves a role, to themselves. Nor
//! does anyone take away what they don't hold, or change an account that holds more than they do.

use std::collections::BTreeSet;

use laravel::validation::invalid;

use crate::kept::{Holder, holder};
use crate::role::RolePermission;
use crate::{Catalog, HasPermissions, HolderTables, Permission, Role, holdings};

/// The error on `roles` or `permissions` when someone grants a permission they don't hold themselves. Translate it
/// by this text.
pub const GRANT_EXCEEDS_OWN: &str = "You can only grant what you hold yourself.";

/// The error on `permissions` when someone takes a permission from a role, or deletes a role, while they don't hold
/// what it loses. Translate it by this text.
pub const TAKING_EXCEEDS_OWN: &str = "You can only take away what you hold yourself.";

/// Fails unless `by` holds every permission that `roles` and `permissions` grant.
///
/// A [system role](Role::is_system) grants the whole [`Catalog`]. Pass only what a change **adds**, so that keeping what someone already has needs nothing more. A super admin holds
/// everything and may grant anything.
///
/// The user pages and roles of this package check it; an application calls it wherever it assigns roles or
/// permissions, such as when it sets up an account. Call it in the transaction that gives them, before
/// [`sync_roles`](HasPermissions::sync_roles): it holds the rows of `roles` until that transaction ends, so none of
/// them changes between the check and the giving.
///
/// # Errors
///
/// A validation error with [`GRANT_EXCEEDS_OWN`] on `roles` when a role grants more, otherwise on `permissions`;
/// or when the permissions can't be read.
pub async fn ensure_may_grant(
    by: &impl HasPermissions,
    roles: &[Role],
    permissions: &[Permission],
) -> laravel::Result<()> {
    ensure_may_grant_for(Some(holder(by)), roles, permissions).await
}

/// As [`ensure_may_grant`], for a change of what `holder` holds: only the roles and permissions it doesn't hold yet
/// count, so keeping what it has needs nothing of `by`.
///
/// Giving yourself a role or permission you don't hold through another is so refused as well. Pass `roles` and
/// `permissions` as the change will set them.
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
    // Nothing chosen, nothing to compare...
    let held_roles = if roles.is_empty() {
        Vec::new()
    } else {
        holder.roles().await?
    };
    let held_permissions = if permissions.is_empty() {
        Vec::new()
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
        .filter(|permission| !held_permissions.iter().any(|held| held == permission.name))
        .copied()
        .collect();

    ensure_may_grant(by, &added_roles, &added_permissions).await
}

/// Whether `a` and `b` are the same holder: of the same kind, with the same key. A user and a service account with
/// the same id are two.
pub fn is_same_holder(a: &impl HasPermissions, b: &impl HasPermissions) -> bool {
    holdings::key(a) == holdings::key(b)
}

pub(crate) async fn ensure_may_grant_for(
    holder: Option<Holder>,
    roles: &[Role],
    permissions: &[Permission],
) -> laravel::Result<()> {
    let Some((key, false)) = holder else {
        return Ok(());
    };
    if roles.is_empty() && permissions.is_empty() {
        return Ok(());
    }
    let held = holdings::of(key).await?;

    if !granted_by(roles).await?.iter().all(|name| held.contains(name)) {
        invalid!(roles => GRANT_EXCEEDS_OWN);
    }
    if !permissions.iter().all(|permission| held.contains(permission.name)) {
        invalid!(permissions => GRANT_EXCEEDS_OWN);
    }

    Ok(())
}

/// Every permission these roles grant, in one query however many roles. Holds the roles as they are until the
/// transaction ends, so what is checked is what is given.
async fn granted_by(roles: &[Role]) -> laravel::Result<BTreeSet<String>> {
    if roles.is_empty() {
        return Ok(BTreeSet::new());
    }
    Role::hold_for_giving(roles.iter().map(|role| role.id)).await?;
    if roles.iter().any(|role| role.is_system) {
        let catalog = laravel::resolve::<Catalog>().await?;
        return Ok(catalog.names().map(str::to_owned).collect());
    }

    Ok(RolePermission::query()
        .filter(RolePermission::role_id.is_in(roles.iter().map(|role| role.id).collect::<Vec<_>>()))
        .pluck(RolePermission::permission)
        .await?
        .into_iter()
        .collect())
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
    let (by_key, by_super_admin) = holder(by);
    let (key, super_admin) = holder(account);
    if super_admin && !by_super_admin && key != by_key {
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

/// The permissions of the [`Catalog`] that `account` holds and `by` doesn't, in the order the interface lists them: why
/// `by` may not [change](may_change) it.
///
/// None when `by` is a super admin or `account` themselves. Read once per request for each, however often asked.
///
/// # Errors
///
/// When the permissions can't be read.
pub async fn held_beyond(by: &impl HasPermissions, account: &impl HasPermissions) -> laravel::Result<Vec<Permission>> {
    let (by_key, by_super_admin) = holder(by);
    let (key, _) = holder(account);
    if by_super_admin || key == by_key {
        return Ok(Vec::new());
    }

    let held = holdings::of(by_key).await?;
    let theirs = holdings::of(key).await?;
    let catalog = laravel::resolve::<Catalog>().await?;
    // A permission no module declares any more grants nothing, so it makes nobody stronger...
    Ok(catalog
        .groups()
        .iter()
        .flat_map(|group| group.permissions)
        .filter(|permission| theirs.contains(permission.name) && !held.contains(permission.name))
        .copied()
        .collect())
}

/// Fails on `permissions` with [`TAKING_EXCEEDS_OWN`] unless the holder holds every one of `taken`.
pub(crate) async fn ensure_may_take_for(holder: Option<Holder>, taken: &[String]) -> laravel::Result<()> {
    let Some((key, false)) = holder else {
        return Ok(());
    };
    if taken.is_empty() {
        return Ok(());
    }

    let held = holdings::of(key).await?;
    if !taken.iter().all(|name| held.contains(name)) {
        invalid!(permissions => TAKING_EXCEEDS_OWN);
    }

    Ok(())
}
