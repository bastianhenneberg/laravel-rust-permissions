//! Roles and permissions for Laravel for Rust applications.
//!
//! Permissions are declared in code, roles live in the database. A user holds
//! permissions through their roles and directly.
#![warn(missing_docs, clippy::missing_errors_doc, clippy::must_use_candidate)]

mod holdings;
mod middleware;
mod role;
mod user;

use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use serde::Serialize;

pub use middleware::RequirePermission;
pub use role::Role;
pub use user::HasPermissions;

/// Registers the package's tables; add it in the app's `with_providers`.
pub struct PermissionsServiceProvider;

impl ServiceProvider for PermissionsServiceProvider {
    fn register(&self, app: &mut Registrar) {
        app.migrations().add(laravel::db::migrations!("database/migrations"));
    }
}

/// A permission as declared in code, such as `crm.contacts.view`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub struct Permission {
    /// The stable key stored in the database, such as `crm.contacts.view`.
    pub name: &'static str,
    /// What people read in the interface, such as "View contacts".
    pub label: &'static str,
}

impl Permission {
    /// Declare a permission, usually as a `const` in the module it belongs to.
    #[must_use]
    pub const fn new(name: &'static str, label: &'static str) -> Self {
        Self { name, label }
    }
}
