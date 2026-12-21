//! Events the package dispatches when roles or what someone holds change, for the application's listeners, such as an
//! audit log.
//!
//! Each is dispatched inside the transaction that makes the change, and only when something changed. Listen with
//! `#[listener(at_dispatch)]` to act in that transaction, so the change and what the listener writes are kept or undone
//! together; other listeners run once it commits. None says who made the change: a listener reads that from where it
//! runs, as the request, command or job that made the change.

use laravel::event::Event;

use crate::{HolderTables, Permission};

/// A role as it was or is: its name and the permissions it grants, sorted by name.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct RoleState {
    /// The name people see.
    pub name: String,
    /// The permissions it grants, sorted by name; the whole catalog for a system role.
    pub permissions: Vec<Permission>,
}

impl RoleState {
    pub(crate) fn new(name: &str, permissions: impl IntoIterator<Item = Permission>) -> Self {
        let mut permissions: Vec<Permission> = permissions.into_iter().collect();
        permissions.sort_unstable();
        permissions.dedup();
        Self {
            name: name.to_owned(),
            permissions,
        }
    }
}

/// A role was created.
#[derive(Debug, Clone, Event)]
#[non_exhaustive]
pub struct RoleCreated {
    /// The new role's key.
    pub role_id: i64,
    /// The role as it was created.
    pub role: RoleState,
}

/// A role was renamed, or the permissions it grants changed.
#[derive(Debug, Clone, Event)]
#[non_exhaustive]
pub struct RoleUpdated {
    /// The role's key.
    pub role_id: i64,
    /// The role before the change.
    pub before: RoleState,
    /// The role after it.
    pub after: RoleState,
}

/// A role was deleted; its holders lost what it granted.
#[derive(Debug, Clone, Event)]
#[non_exhaustive]
pub struct RoleDeleted {
    /// The key the role had.
    pub role_id: i64,
    /// The role as it was.
    pub role: RoleState,
}

/// A holder was given roles or lost some.
#[derive(Debug, Clone, Event)]
#[non_exhaustive]
pub struct RolesChanged {
    /// The kind of holder, by its tables, such as [`HolderTables::USERS`].
    pub holder: HolderTables,
    /// The holder's key.
    pub holder_id: i64,
    /// The names of the roles it held before, sorted.
    pub before: Vec<String>,
    /// The names of the roles it holds now, sorted.
    pub after: Vec<String>,
}

/// A holder was given permissions directly, besides its roles, or lost some of those.
#[derive(Debug, Clone, Event)]
#[non_exhaustive]
pub struct DirectPermissionsChanged {
    /// The kind of holder, by its tables, such as [`HolderTables::USERS`].
    pub holder: HolderTables,
    /// The holder's key.
    pub holder_id: i64,
    /// The permissions it was given directly before, sorted by name.
    pub before: Vec<Permission>,
    /// The permissions it is given directly now, sorted by name.
    pub after: Vec<Permission>,
}

/// A holder's roles and direct permissions were set together, and at least one of them changed.
///
/// [`sync_access`](crate::HasPermissions::sync_access) dispatches it once for both, where
/// [`sync_roles`](crate::HasPermissions::sync_roles) and [`sync_permissions`](crate::HasPermissions::sync_permissions)
/// dispatch [`RolesChanged`] and [`DirectPermissionsChanged`]. A list that didn't change is the same before and after.
#[derive(Debug, Clone, Event)]
#[non_exhaustive]
pub struct AccessChanged {
    /// The kind of holder, by its tables, such as [`HolderTables::USERS`].
    pub holder: HolderTables,
    /// The holder's key.
    pub holder_id: i64,
    /// The names of the roles it held before, sorted.
    pub roles_before: Vec<String>,
    /// The names of the roles it holds now, sorted.
    pub roles_after: Vec<String>,
    /// The permissions it was given directly before, sorted by name.
    pub permissions_before: Vec<Permission>,
    /// The permissions it is given directly now, sorted by name.
    pub permissions_after: Vec<Permission>,
}
