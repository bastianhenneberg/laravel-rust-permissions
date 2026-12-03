//! Nobody hands out more than they hold: neither to others nor, by giving themselves a role, to themselves.

use std::collections::BTreeSet;

use laravel::validation::invalid;

use crate::kept::{Holder, holder};
use crate::role::RolePermission;
use crate::{Catalog, HasPermissions, Permission, Role, holdings};

/// The error on `roles` or `permissions` when someone grants a permission they don't hold themselves. Translate it
/// by this text.
pub const GRANT_EXCEEDS_OWN: &str = "You can only grant what you hold yourself.";

/// Fails unless `by` holds every permission that `roles` and `permissions` grant: a [system role](Role::is_system)
/// grants the whole [`Catalog`]. Pass only what a change **adds**, so that keeping what someone already has needs
/// nothing more. A super admin holds everything and may grant anything.
///
/// The user pages and roles of this package check it; an application calls it wherever it assigns roles or
/// permissions, such as when it sets up an account.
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

pub(crate) async fn ensure_may_grant_for(
    holder: Option<Holder>,
    roles: &[Role],
    permissions: &[Permission],
) -> laravel::Result<()> {
    let Some((id, false)) = holder else {
        return Ok(());
    };
    if roles.is_empty() && permissions.is_empty() {
        return Ok(());
    }
    let held = holdings::of(id).await?;

    if !granted_by(roles).await?.iter().all(|name| held.contains(name)) {
        invalid!(roles => GRANT_EXCEEDS_OWN);
    }
    if !permissions.iter().all(|permission| held.contains(permission.name)) {
        invalid!(permissions => GRANT_EXCEEDS_OWN);
    }

    Ok(())
}

/// Every permission these roles grant, in one query however many roles.
async fn granted_by(roles: &[Role]) -> laravel::Result<BTreeSet<String>> {
    if roles.iter().any(|role| role.is_system) {
        let catalog = laravel::resolve::<Catalog>().await?;
        return Ok(catalog.names().map(str::to_owned).collect());
    }
    if roles.is_empty() {
        return Ok(BTreeSet::new());
    }

    Ok(RolePermission::query()
        .filter(RolePermission::role_id.is_in(roles.iter().map(|role| role.id).collect::<Vec<_>>()))
        .pluck(RolePermission::permission)
        .await?
        .into_iter()
        .collect())
}
