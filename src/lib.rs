//! Roles and permissions for Laravel for Rust applications.
//!
//! Permissions are declared in code, roles live in the database. A user holds
//! permissions through their roles and directly.

mod holdings;
mod middleware;
mod role;
mod user;

use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use serde::Serialize;

pub use middleware::RequirePermission;
pub use role::{Role, RolePermission};
pub use user::{HasPermissions, UserPermission, UserRole};

pub struct PermissionsServiceProvider;

impl ServiceProvider for PermissionsServiceProvider {
    fn register(&self, app: &mut Registrar) {
        app.migrations().add(laravel::db::migrations!("database/migrations"));
    }
}

/// A permission as declared in code, such as `crm.contacts.view`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub struct Permission {
    pub name: &'static str,
    pub label: &'static str,
}

impl Permission {
    pub const fn new(name: &'static str, label: &'static str) -> Self {
        Self { name, label }
    }
}
