//! Roles and permissions for Laravel for Rust applications.
//!
//! Permissions are declared in code, roles live in the database. A user holds
//! permissions through their roles and directly.
//!
//! Nobody hands out more than they hold: roles and the user pages refuse to grant a permission the person
//! granting doesn't hold, and [`ensure_may_grant`] makes the same check wherever else roles or permissions are
//! given. Nor does anyone take away what they don't hold: roles refuse to lose a permission the person changing or
//! deleting them doesn't hold, and [`may_change`] tells whether someone may change an account at all, which holds
//! nothing more than they do, and [`held_beyond`] what stands in the way. A super admin holds everything.
#![warn(
    missing_docs,
    missing_debug_implementations,
    clippy::clone_on_ref_ptr,
    clippy::missing_errors_doc,
    clippy::must_use_candidate
)]

mod access;
mod catalog;
mod commands;
mod grant;
mod holdings;
mod kept;
mod menu;
mod middleware;
mod password;
mod role;
pub mod roles;
mod switch;
#[cfg(feature = "ui")]
mod ui;
mod user;

use laravel::auth::Authenticatable;
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use laravel::routing::{Router, resource};
use serde::Serialize;

use crate::password::Passwords;
use crate::user::Holders;

pub use access::Access;
pub use catalog::{Catalog, PermissionGroup, UNDECLARED};
pub use grant::{
    GRANT_EXCEEDS_OWN, TAKING_EXCEEDS_OWN, ensure_may_grant, ensure_may_grant_to, held_beyond, is_same_holder,
    may_change, read_permissions_of,
};
pub use kept::{KEPT_FOR_SELF, KeptForSelf};
pub use menu::{MenuItem, menu};
pub use middleware::RequirePermission;
pub use password::{PASSWORD_REQUIRED, PasswordConfirmation};
pub use role::{INVISIBLE_CHARACTERS, NAME_TAKEN, Role, RoleInput, SYSTEM_ROLE_LOCKED};
pub use switch::administration;
#[cfg(feature = "ui")]
pub use ui::assert_ui_current;
pub use user::{HasPermissions, HolderTables};

laravel::db::migrations!(fn migrations = "database/migrations");

/// The messages of the package's own errors, each with a name to translate it under, such as
/// `validation.permissions_grant_exceeds_own`.
///
/// Translate them by these names, not by their English text, which may change in a patch release; a message added
/// later joins the list.
pub const MESSAGES: &[(&str, &str)] = &[
    ("permissions_undeclared", UNDECLARED),
    ("permissions_grant_exceeds_own", GRANT_EXCEEDS_OWN),
    ("permissions_taking_exceeds_own", TAKING_EXCEEDS_OWN),
    ("permissions_kept_for_self", KEPT_FOR_SELF),
    ("permissions_name_taken", NAME_TAKEN),
    ("permissions_system_role_locked", SYSTEM_ROLE_LOCKED),
    ("permissions_invisible_characters", INVISIBLE_CHARACTERS),
    ("permissions_password_required", PASSWORD_REQUIRED),
];

/// Registers the package's tables and the application's [`Catalog`]; add it in the app's `with_providers`.
#[derive(Debug)]
pub struct PermissionsServiceProvider {
    catalog: Catalog,
    kept: KeptForSelf,
    passwords: Passwords,
    holders: Holders,
}

impl PermissionsServiceProvider {
    /// The provider for an application that declares these permissions.
    #[must_use]
    pub fn new(catalog: Catalog) -> Self {
        Self {
            catalog,
            kept: KeptForSelf::default(),
            passwords: Passwords::default(),
            holders: Holders::default(),
        }
    }

    /// Permissions that nobody can take from themselves, such as the one to manage roles: saving or
    /// deleting a role that would do it is undone, with [`KEPT_FOR_SELF`] as the error on
    /// `permissions`. The application's own pages check the same through [`KeptForSelf`]. `U` is the
    /// application's user type. A super admin is exempt.
    ///
    /// ```ignore
    /// PermissionsServiceProvider::new(catalog).keep_for_self::<User>([MANAGE_USERS, MANAGE_ROLES])
    /// ```
    #[must_use]
    pub fn keep_for_self<U>(mut self, permissions: impl IntoIterator<Item = Permission>) -> Self
    where
        U: Authenticatable + HasPermissions + Send + 'static,
    {
        self.kept = KeptForSelf::new::<U>(permissions.into_iter().collect());
        self
    }

    /// How to check the password of whoever changes what anyone may do through a role: on the role routes,
    /// changing the permissions of a role someone holds, or deleting it, needs `current_password`, which `confirmation`
    /// checks, else [`PASSWORD_REQUIRED`]. Without it those changes fail with a server error.
    #[must_use]
    pub fn confirm_passwords_with(mut self, confirmation: impl PasswordConfirmation) -> Self {
        self.passwords = Passwords::new(confirmation);
        self
    }

    /// Kinds of holders besides users, such as service accounts, by their [`HolderTables`]. Changing the permissions
    /// of a role one of them holds, or deleting it, then needs the password as well, as for a role a user holds.
    ///
    /// ```ignore
    /// PermissionsServiceProvider::new(catalog)
    ///     .keep_for_self::<User>([MANAGE_ROLES])
    ///     .confirm_passwords_with(CurrentPassword)
    ///     .other_holders([SERVICE_ACCOUNT_TABLES])
    /// ```
    #[must_use]
    pub fn other_holders(mut self, tables: impl IntoIterator<Item = HolderTables>) -> Self {
        self.holders.add(tables);
        self
    }
}

impl ServiceProvider for PermissionsServiceProvider {
    fn register(&self, app: &mut Registrar) {
        app.migrations().add(migrations());
        app.discover(env!("CARGO_CRATE_NAME"));
        app.instance(self.catalog.clone());
        app.instance(self.kept.clone());
        app.instance(self.passwords.clone());
        app.instance(self.holders.clone());
    }
}

/// The routes for managing roles under `/roles`, answering while [`administration`] is on. Mount them under the
/// prefix you choose, in a group that checks who may use them:
///
/// ```ignore
/// route.prefix("/admin").middleware(RequirePermission::<User>::new(MANAGE_ROLES)).group(laravel_rust_permissions::routes);
/// ```
pub fn routes(route: &mut Router) {
    route.middleware(switch::WhileSwitchedOn).group(|route| {
        #[cfg(feature = "ui")]
        resource!(roles);
        #[cfg(not(feature = "ui"))]
        resource!(roles::{index, show, store, update, destroy});
    });
}

/// Declares a [`Permission`] whose label is the key of its translation: `permissions.` and its name.
///
/// ```
/// use laravel_rust_permissions::{Permission, permission};
///
/// const VIEW_CONTACTS: Permission = permission!("crm.contacts.view");
///
/// assert_eq!(VIEW_CONTACTS.label, "permissions.crm.contacts.view");
/// ```
#[macro_export]
macro_rules! permission {
    ($name:literal) => {
        $crate::Permission::new($name, concat!("permissions.", $name))
    };
}

/// A permission as declared in code, such as `crm.contacts.view`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub struct Permission {
    /// The stable key stored in the database, such as `crm.contacts.view`.
    pub name: &'static str,
    /// What people read in the interface, such as "View contacts", or the key of its translation.
    pub label: &'static str,
}

impl Permission {
    /// Declare a permission, usually as a `const` in the module it belongs to.
    #[must_use]
    pub const fn new(name: &'static str, label: &'static str) -> Self {
        Self { name, label }
    }
}
