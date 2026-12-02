use laravel::db;
use laravel::model::{create, model};
use laravel::time::Timestamp;

use crate::{Permission, holdings};

#[model]
pub struct Role {
    pub id: i64,
    pub name: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct RolePermission {
    pub id: i64,
    pub role_id: i64,
    pub permission: String,
}

impl Role {
    pub async fn grant(&self, permission: &Permission) -> laravel::Result<()> {
        RolePermission::first_or_create(
            RolePermission::role_id.eq(self.id) & RolePermission::permission.eq(permission.name),
            create!(RolePermission {
                role_id: self.id,
                permission: permission.name,
            }),
        )
        .await?;

        holdings::forget_everyone().await;

        Ok(())
    }

    pub async fn revoke(&self, permission: &Permission) -> laravel::Result<()> {
        RolePermission::query()
            .filter(RolePermission::role_id.eq(self.id) & RolePermission::permission.eq(permission.name))
            .delete()
            .await?;

        holdings::forget_everyone().await;

        Ok(())
    }

    /// Replace the role's permissions with exactly these, all or nothing.
    pub async fn sync_permissions(&self, permissions: &[Permission]) -> laravel::Result<()> {
        db::transaction(async |_| {
            RolePermission::query()
                .filter(RolePermission::role_id.eq(self.id))
                .delete()
                .await?;

            for permission in permissions {
                self.grant(permission).await?;
            }

            Ok(())
        })
        .await?;

        holdings::forget_everyone().await;

        Ok(())
    }

    pub async fn permissions(&self) -> laravel::Result<Vec<String>> {
        RolePermission::query()
            .filter(RolePermission::role_id.eq(self.id))
            .order_by(RolePermission::permission)
            .pluck(RolePermission::permission)
            .await
    }
}
