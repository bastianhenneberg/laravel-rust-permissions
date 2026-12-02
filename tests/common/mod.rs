use laravel::auth::{Authenticatable, RememberToken};
use laravel::foundation::ApplicationBuilder;
use laravel::hash::PasswordHash;
use laravel::model::{self, create, model};
use laravel::testing::prelude::*;
use laravel_rust_permissions::{HasPermissions, Permission, PermissionsServiceProvider, RequirePermission};

pub const VIEW_CONTACTS: Permission = Permission::new("crm.contacts.view", "View contacts");
pub const DELETE_CONTACTS: Permission = Permission::new("crm.contacts.delete", "Delete contacts");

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

impl User {
    pub async fn named(name: &str) -> laravel::Result<Self> {
        create!(User {
            name,
            password: "secret"
        })
        .await
    }
}

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_migrations(laravel::db::migrations!("tests/migrations"))
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_providers(|providers| {
            providers.add(PermissionsServiceProvider);
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route
                    .get("/contacts", async || "contacts")
                    .middleware(RequirePermission::<User>::new(VIEW_CONTACTS));
                route
                    .get("/contacts/either", async || "either")
                    .middleware(RequirePermission::<User>::any([VIEW_CONTACTS, DELETE_CONTACTS]));
                route
                    .get("/contacts/both", async || "both")
                    .middleware(RequirePermission::<User>::all([VIEW_CONTACTS, DELETE_CONTACTS]));
            });
        })
        .with_envs([("DB_CONNECTION", "postgres"), ("SESSION_DRIVER", "memory")])
        .refresh_database()
}

pub fn create() -> Application {
    configure().create()
}
