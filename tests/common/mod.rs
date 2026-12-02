use laravel::foundation::ApplicationBuilder;
use laravel::model::{create, model};
use laravel::testing::prelude::*;
use laravel_rust_permissions::{HasPermissions, PermissionsServiceProvider};

#[model]
pub struct User {
    pub id: i64,
    pub name: String,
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
        create!(User { name }).await
    }
}

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_migrations(laravel::db::migrations!("tests/migrations"))
        .with_providers(|providers| {
            providers.add(PermissionsServiceProvider);
        })
        .with_envs([("DB_CONNECTION", "postgres")])
        .refresh_database()
}

pub fn create() -> Application {
    configure().create()
}
