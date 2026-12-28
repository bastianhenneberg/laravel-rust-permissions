use laravel::auth::{Authenticatable, RememberToken, RequireScopes};
use laravel::foundation::ApplicationBuilder;
use laravel::hash::{self, Password, PasswordHash};
#[cfg(feature = "ui")]
use laravel::inertia;
use laravel::model::{self, create, model};
use laravel::testing::prelude::*;
use laravel::validation::invalid;
#[cfg(feature = "ui")]
use laravel::view::Html;
use laravel_rust_permissions::{
    Catalog, HasPermissions, HolderTables, PasswordConfirmation, Permission, PermissionGroup,
    PermissionsServiceProvider, RequirePermission, RoleManager, text,
};

laravel::db::migrations!(fn migrations = "tests/migrations");

pub const VIEW_CONTACTS: Permission = Permission::new("crm.contacts.view", text!("View contacts"));
pub const DELETE_CONTACTS: Permission = Permission::new("crm.contacts.delete", text!("Delete contacts"));
pub const MANAGE_ROLES: Permission = Permission::new("admin.roles.manage", text!("Manage roles"));

#[model]
#[derive(Authenticatable)]
pub struct User {
    pub id: i64,
    #[auth(username)]
    pub name: String,
    #[serde(skip)]
    pub password: PasswordHash,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    #[default]
    pub is_super_admin: bool,
}

impl HasPermissions for User {
    fn permission_holder_id(&self) -> i64 {
        self.id
    }

    fn is_super_admin(&self) -> bool {
        self.is_super_admin
    }
}

impl RoleManager for User {
    async fn may_manage_roles(&self) -> laravel::Result<bool> {
        self.has_permission(&MANAGE_ROLES).await
    }
}

impl User {
    pub async fn named(name: &str) -> laravel::Result<Self> {
        create!(User {
            name,
            password: "secret"
        })
        .await
    }
}

pub const ROBOT_TABLES: HolderTables = HolderTables {
    roles: "robot_roles",
    permissions: "robot_permissions",
    key: "robot_id",
};

/// A second kind of holder, with tables of its own.
#[model]
pub struct Robot {
    pub id: i64,
    pub name: String,
}

impl HasPermissions for Robot {
    fn holder_tables(&self) -> HolderTables {
        ROBOT_TABLES
    }

    fn permission_holder_id(&self) -> i64 {
        self.id
    }
}

#[cfg(feature = "ui")]
pub struct Pages;

#[cfg(feature = "ui")]
impl inertia::Middleware for Pages {
    fn root_view(&self, page: &inertia::RootPage<'_>) -> laravel::Result<Html> {
        Ok(Html::raw(format!(
            "<html><head>{}</head><body>{}</body></html>",
            page.head(),
            page.body()
        )))
    }
}

pub fn catalog() -> Catalog {
    Catalog::new([
        PermissionGroup::new(text!("CRM"), &[VIEW_CONTACTS, DELETE_CONTACTS]),
        PermissionGroup::new(text!("Administration"), &[MANAGE_ROLES]),
    ])
}

pub const WRONG_PASSWORD: &str = "That is not your password.";

/// The application's password check: the signed-in user's own password.
pub struct CurrentPassword;

impl PasswordConfirmation for CurrentPassword {
    async fn confirm(&self, request: &Request, password: &Password) -> laravel::Result<()> {
        let user = request.user::<User>().await?.or_abort(401)?;
        if !hash::check(password, &user.password).await {
            invalid!(current_password => WRONG_PASSWORD);
        }

        Ok(())
    }
}

pub fn configure() -> ApplicationBuilder {
    configure_with(
        PermissionsServiceProvider::new::<User>(catalog())
            .keep_for_self([MANAGE_ROLES])
            .confirm_passwords_with(CurrentPassword)
            .other_holders([ROBOT_TABLES]),
    )
}

pub fn configure_with(permissions: PermissionsServiceProvider) -> ApplicationBuilder {
    configure_without_refresh(permissions).refresh_database()
}

/// The test application without a test's copy of the database and its transaction.
pub fn configure_without_refresh(permissions: PermissionsServiceProvider) -> ApplicationBuilder {
    Application::configure()
        // Not the crate's own directory, whose `lang` the application would read as its own: the German texts must come
        // from the package.
        .for_testing(concat!(env!("CARGO_MANIFEST_DIR"), "/tests"))
        .with_migrations(migrations())
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_providers(|providers| {
            providers.add(permissions);
            // The page types, as an application generates them. The pages get their links as props, so the package's
            // routes need no actions.
            #[cfg(feature = "ui")]
            providers.add(
                laravel_rust_wayfinder::WayfinderServiceProvider::new().except(["laravel_rust_permissions::roles"]),
            );
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route
                    .get("/contacts", async || "contacts")
                    .middleware(RequirePermission::<User>::new(VIEW_CONTACTS));
                route
                    .get("/contacts/scoped", async || "scoped")
                    .middleware(RequirePermission::<User>::new(VIEW_CONTACTS))
                    .middleware(RequireScopes::all(["contacts:read"]));
                route
                    .get("/contacts/either", async || "either")
                    .middleware(RequirePermission::<User>::any([VIEW_CONTACTS, DELETE_CONTACTS]));
                route
                    .get("/contacts/both", async || "both")
                    .middleware(RequirePermission::<User>::all([VIEW_CONTACTS, DELETE_CONTACTS]));
                route.get(
                    "/contacts/authorized",
                    async |request: Request| -> laravel::Result<&'static str> {
                        request.authorize::<User, _, _>(VIEW_CONTACTS, ()).await?;
                        Ok("authorized")
                    },
                );
                route
                    .get("/nothing/either", async || "either")
                    .middleware(RequirePermission::<User>::any([]));
                route
                    .get("/nothing/all", async || "all")
                    .middleware(RequirePermission::<User>::all([]));
                route.prefix("/admin").group(laravel_rust_permissions::routes::<User>);
            });
        })
        .with_middleware(|middleware, _| {
            #[cfg(feature = "ui")]
            middleware.web(|web| {
                web.append(inertia::middleware(Pages));
            });
            #[cfg(not(feature = "ui"))]
            let _ = middleware;
        })
        .with_envs([
            ("DB_CONNECTION", "postgres"),
            ("MAIL_MAILER", "log"),
            ("SESSION_DRIVER", "memory"),
        ])
}

pub fn create() -> Application {
    configure().create()
}
