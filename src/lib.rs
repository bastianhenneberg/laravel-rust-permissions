//! Roles and permissions for Laravel for Rust applications.
//!
//! Early release: the API may still change before 1.0. Versions follow semver, so a change that breaks your code
//! comes with a new minor version (0.x) and a note in CHANGELOG.md. It is already in use in a real application.
//! Report vulnerabilities privately as described in [SECURITY.md].
//!
//! [SECURITY.md]: https://github.com/bastianhenneberg/laravel-rust-permissions/blob/main/SECURITY.md
//!
//! Permissions are declared in code, roles live in the database. A user holds
//! permissions through their roles and directly.
//!
//! Nobody hands out more than they hold: roles and the user pages refuse to grant a permission the person
//! granting doesn't hold, and [`ensure_may_grant`] makes the same check wherever else roles or permissions are
//! given. Nor does anyone take away what they don't hold: roles refuse to lose a permission the person changing or
//! deleting them doesn't hold, and [`may_change`] tells whether someone may change an account at all, which holds
//! nothing more than they do, and [`held_beyond`] what stands in the way. A super admin holds everything.
#![cfg_attr(docsrs, feature(doc_cfg))]
#![warn(
    missing_docs,
    missing_debug_implementations,
    clippy::clone_on_ref_ptr,
    clippy::missing_errors_doc,
    clippy::must_use_candidate
)]

mod ability;
mod access;
mod actor;
mod catalog;
mod commands;
pub mod events;
mod grant;
mod holdings;
mod kept;
mod menu;
mod messages;
mod middleware;
mod password;
mod role;
pub mod roles;
mod switch;
#[cfg(feature = "ui")]
mod ui;
mod user;

use std::cmp::Ordering;
use std::hash::{Hash, Hasher};

use laravel::auth::{Authenticatable, Authenticate};
use laravel::container::{Container, Registrar};
use laravel::foundation::ServiceProvider;
use laravel::routing::{Router, resource};
use serde::Serialize;

use crate::actor::RequestActor;
use crate::password::Passwords;
use crate::user::HolderKinds;

pub use ability::HeldPermission;
pub use access::Access;
pub use catalog::{Catalog, PermissionGroup};
pub use grant::{ensure_may_grant, ensure_may_grant_to, held_beyond, is_same_holder, may_change, read_permissions_of};
pub use kept::KeptForSelf;
pub use laravel_rust_support::MenuItem;
pub use menu::menu;
pub use messages::{
    GRANT_EXCEEDS_OWN, INVISIBLE_CHARACTERS, KEPT_FOR_SELF, MESSAGES, NAME_TAKEN, PASSWORD_REQUIRED,
    PERMISSIONS_AS_LIST, SYSTEM_ROLE_LOCKED, TAKING_EXCEEDS_OWN, UNDECLARED, UNKNOWN_ROLE,
};
pub use middleware::RequirePermission;
pub use password::PasswordConfirmation;
pub use role::{Role, RoleChanges, RoleInput};
pub use switch::administration;
#[cfg(feature = "ui")]
pub use ui::assert_ui_current;
pub use user::{HasPermissions, HolderTables, RoleManager};

laravel::db::migrations!(fn migrations = "database/migrations");

/// Registers the package's tables and the application's [`Catalog`]; add it in the app's `with_providers`.
#[derive(Debug)]
pub struct PermissionsServiceProvider {
    catalog: Catalog,
    actor: RequestActor,
    kept: KeptForSelf,
    passwords: Passwords,
    holder_kinds: HolderKinds,
}

impl PermissionsServiceProvider {
    /// The provider for an application whose users are of type `U` and that declares these permissions. The role
    /// routes ask `U` who sends a request, and refuse a guest with `401`.
    ///
    /// ```no_run
    /// # #[laravel::model::model]
    /// # #[derive(laravel::auth::Authenticatable)]
    /// # pub struct User {
    /// #     pub id: i64,
    /// #     #[auth(username)]
    /// #     pub name: String,
    /// #     #[serde(skip)]
    /// #     pub password: laravel::hash::PasswordHash,
    /// #     #[serde(skip)]
    /// #     pub remember_token: Option<laravel::auth::RememberToken>,
    /// #     #[default]
    /// #     pub is_super_admin: bool,
    /// # }
    /// # impl laravel_rust_permissions::HasPermissions for User {
    /// #     fn permission_holder_id(&self) -> i64 { self.id }
    /// # }
    /// # impl laravel_rust_permissions::RoleManager for User {
    /// #     async fn may_manage_roles(&self) -> laravel::Result<bool> { Ok(true) }
    /// # }
    /// # use laravel_rust_permissions::PermissionsServiceProvider;
    /// # mod permissions { pub fn catalog() -> laravel_rust_permissions::Catalog { laravel_rust_permissions::Catalog::new([]) } }
    /// # fn main() {
    /// # let _ =
    /// PermissionsServiceProvider::new::<User>(permissions::catalog())
    /// # ;
    /// # }
    /// ```
    #[must_use]
    pub fn new<U>(catalog: Catalog) -> Self
    where
        U: Authenticatable + HasPermissions + Send + 'static,
    {
        Self {
            catalog,
            actor: RequestActor::new::<U>(),
            kept: KeptForSelf::default(),
            passwords: Passwords::default(),
            holder_kinds: HolderKinds::default(),
        }
    }

    /// Permissions that nobody can take from themselves, such as the one to manage roles: saving or
    /// deleting a role that would do it is undone, with [`KEPT_FOR_SELF`] as the error on
    /// `permissions`. The application's own pages check the same through [`KeptForSelf`]. A super admin is exempt.
    ///
    /// ```no_run
    /// # #[laravel::model::model]
    /// # #[derive(laravel::auth::Authenticatable)]
    /// # pub struct User {
    /// #     pub id: i64,
    /// #     #[auth(username)]
    /// #     pub name: String,
    /// #     #[serde(skip)]
    /// #     pub password: laravel::hash::PasswordHash,
    /// #     #[serde(skip)]
    /// #     pub remember_token: Option<laravel::auth::RememberToken>,
    /// #     #[default]
    /// #     pub is_super_admin: bool,
    /// # }
    /// # impl laravel_rust_permissions::HasPermissions for User {
    /// #     fn permission_holder_id(&self) -> i64 { self.id }
    /// # }
    /// # impl laravel_rust_permissions::RoleManager for User {
    /// #     async fn may_manage_roles(&self) -> laravel::Result<bool> { Ok(true) }
    /// # }
    /// # pub const MANAGE_ROLES: laravel_rust_permissions::Permission = laravel_rust_permissions::Permission::new("admin.roles.manage", "Manage roles");
    /// # const MANAGE_USERS: laravel_rust_permissions::Permission = laravel_rust_permissions::Permission::new("admin.users.manage", "Manage users");
    /// # use laravel_rust_permissions::PermissionsServiceProvider;
    /// # fn main() {
    /// # let catalog = laravel_rust_permissions::Catalog::new([laravel_rust_permissions::PermissionGroup::new("Administration", &[MANAGE_ROLES])]);
    /// # let _ =
    /// PermissionsServiceProvider::new::<User>(catalog).keep_for_self([MANAGE_USERS, MANAGE_ROLES])
    /// # ;
    /// # }
    /// ```
    #[must_use]
    pub fn keep_for_self(mut self, permissions: impl IntoIterator<Item = Permission>) -> Self {
        self.kept = KeptForSelf::new(permissions.into_iter().collect());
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
    /// ```no_run
    /// # #[laravel::model::model]
    /// # #[derive(laravel::auth::Authenticatable)]
    /// # pub struct User {
    /// #     pub id: i64,
    /// #     #[auth(username)]
    /// #     pub name: String,
    /// #     #[serde(skip)]
    /// #     pub password: laravel::hash::PasswordHash,
    /// #     #[serde(skip)]
    /// #     pub remember_token: Option<laravel::auth::RememberToken>,
    /// #     #[default]
    /// #     pub is_super_admin: bool,
    /// # }
    /// # impl laravel_rust_permissions::HasPermissions for User {
    /// #     fn permission_holder_id(&self) -> i64 { self.id }
    /// # }
    /// # impl laravel_rust_permissions::RoleManager for User {
    /// #     async fn may_manage_roles(&self) -> laravel::Result<bool> { Ok(true) }
    /// # }
    /// # pub const MANAGE_ROLES: laravel_rust_permissions::Permission = laravel_rust_permissions::Permission::new("admin.roles.manage", "Manage roles");
    /// # struct CurrentPassword;
    /// # impl laravel_rust_permissions::PasswordConfirmation for CurrentPassword {
    /// #     async fn confirm(&self, _: &laravel::http::Request, _: &laravel::hash::Password) -> laravel::Result<()> { Ok(()) }
    /// # }
    /// # const SERVICE_ACCOUNT_TABLES: laravel_rust_permissions::HolderTables = laravel_rust_permissions::HolderTables { roles: "service_account_roles", permissions: "service_account_permissions", key: "service_account_id" };
    /// # use laravel_rust_permissions::PermissionsServiceProvider;
    /// # fn main() {
    /// # let catalog = laravel_rust_permissions::Catalog::new([laravel_rust_permissions::PermissionGroup::new("Administration", &[MANAGE_ROLES])]);
    /// # let _ =
    /// PermissionsServiceProvider::new::<User>(catalog)
    ///     .keep_for_self([MANAGE_ROLES])
    ///     .confirm_passwords_with(CurrentPassword)
    ///     .other_holders([SERVICE_ACCOUNT_TABLES])
    /// # ;
    /// # }
    /// ```
    #[must_use]
    pub fn other_holders(mut self, tables: impl IntoIterator<Item = HolderTables>) -> Self {
        self.holder_kinds.add(tables);
        self
    }
}

impl ServiceProvider for PermissionsServiceProvider {
    fn register(&self, app: &mut Registrar) {
        app.migrations().add(migrations());
        app.discover(env!("CARGO_CRATE_NAME"));
        app.instance(self.catalog.clone());
        app.instance(self.actor);
        app.instance(self.kept.clone());
        app.instance(self.passwords.clone());
        app.instance(self.holder_kinds.clone());
    }

    /// Refuses to start with a permission declared twice, which would make two permissions one in the database.
    fn boot(&self, _app: &Container) -> impl Future<Output = laravel::Result<()>> + Send {
        std::future::ready(self.catalog.ensure_names_unique())
    }
}

/// The routes for managing roles under `/roles`, answering while [`administration`] is on.
///
/// They bring their guard with them: the framework's `Authenticate`, which sends a guest to the login page, and
/// [`RoleManager::may_manage_roles`], which answers `404` to everyone else who may not manage roles. Mount them under
/// the prefix you choose:
///
/// ```no_run
/// # #[laravel::model::model]
/// # #[derive(laravel::auth::Authenticatable)]
/// # pub struct User {
/// #     pub id: i64,
/// #     #[auth(username)]
/// #     pub name: String,
/// #     #[serde(skip)]
/// #     pub password: laravel::hash::PasswordHash,
/// #     #[serde(skip)]
/// #     pub remember_token: Option<laravel::auth::RememberToken>,
/// #     #[default]
/// #     pub is_super_admin: bool,
/// # }
/// # impl laravel_rust_permissions::HasPermissions for User {
/// #     fn permission_holder_id(&self) -> i64 { self.id }
/// # }
/// # impl laravel_rust_permissions::RoleManager for User {
/// #     async fn may_manage_roles(&self) -> laravel::Result<bool> { Ok(true) }
/// # }
/// # fn main() {
/// # laravel::Application::configure().with_routing(|routing, _| {
/// #     routing.web(|route| {
/// route.prefix("/admin").group(laravel_rust_permissions::routes::<User>);
/// #     });
/// # });
/// # }
/// ```
pub fn routes<U: RoleManager>(route: &mut Router) {
    route
        .middleware(switch::while_switched_on())
        .middleware(Authenticate)
        .middleware(middleware::MayManageRoles::<U>::new())
        .group(|route| {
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
/// assert_eq!(VIEW_CONTACTS.label(), "permissions.crm.contacts.view");
/// ```
#[macro_export]
macro_rules! permission {
    ($name:literal) => {
        $crate::Permission::new($name, concat!("permissions.", $name))
    };
}

/// A permission as declared in code, such as `crm.contacts.view`. Two permissions with the same name are the same
/// permission, whatever their labels; they sort by name.
#[derive(Debug, Clone, Copy, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub struct Permission {
    name: &'static str,
    label: &'static str,
}

impl Permission {
    /// Declare a permission, usually as a `const` in the module it belongs to, or with [`permission!`].
    #[must_use]
    pub const fn new(name: &'static str, label: &'static str) -> Self {
        Self { name, label }
    }

    /// The stable key stored in the database, such as `crm.contacts.view`.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        self.name
    }

    /// What people read in the interface, such as "View contacts", or the key of its translation, such as
    /// `permissions.crm.contacts.view`.
    #[must_use]
    pub const fn label(&self) -> &'static str {
        self.label
    }
}

impl PartialEq for Permission {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
    }
}

impl Eq for Permission {}

impl Hash for Permission {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.name.hash(state);
    }
}

impl PartialOrd for Permission {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Permission {
    fn cmp(&self, other: &Self) -> Ordering {
        self.name.cmp(other.name)
    }
}

// The README's examples need an application, so they compile without running, and with the pages' types.
#[doc = include_str!("../README.md")]
#[cfg(all(doctest, feature = "ui"))]
struct ReadmeDoctests;

#[doc = include_str!("../README.de.md")]
#[cfg(all(doctest, feature = "ui"))]
struct ReadmeDoctestsGerman;
