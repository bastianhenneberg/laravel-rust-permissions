use std::collections::BTreeSet;
use std::future::Future;

use laravel::db;
use laravel::model::{create, model};

use crate::{Permission, Role, holdings};

#[model]
pub struct UserRole {
    pub id: i64,
    pub user_id: i64,
    pub role_id: i64,
}

#[model]
pub struct UserPermission {
    pub id: i64,
    pub user_id: i64,
    pub permission: String,
}

/// Implemented by the application's user model to hold roles and permissions.
pub trait HasPermissions: Sync {
    fn permission_holder_id(&self) -> i64;

    /// A super admin holds every permission, whatever their roles say.
    fn is_super_admin(&self) -> bool {
        false
    }

    fn has_permission(&self, permission: &Permission) -> impl Future<Output = laravel::Result<bool>> + Send {
        self.has_any_permission(std::slice::from_ref(permission))
    }

    fn has_any_permission(&self, permissions: &[Permission]) -> impl Future<Output = laravel::Result<bool>> + Send {
        async move {
            if self.is_super_admin() {
                return Ok(true);
            }

            let held = holdings::of(self.permission_holder_id()).await?;

            Ok(permissions.iter().any(|permission| held.contains(permission.name)))
        }
    }

    fn has_all_permissions(&self, permissions: &[Permission]) -> impl Future<Output = laravel::Result<bool>> + Send {
        async move {
            if self.is_super_admin() {
                return Ok(true);
            }

            let held = holdings::of(self.permission_holder_id()).await?;

            Ok(permissions.iter().all(|permission| held.contains(permission.name)))
        }
    }

    /// Every permission the user holds, through roles and directly. A super admin's own entries only.
    fn permissions(&self) -> impl Future<Output = laravel::Result<BTreeSet<String>>> + Send {
        async move { Ok(holdings::of(self.permission_holder_id()).await?.as_ref().clone()) }
    }

    fn roles(&self) -> impl Future<Output = laravel::Result<Vec<Role>>> + Send {
        async move {
            let roles = UserRole::query()
                .filter(UserRole::user_id.eq(self.permission_holder_id()))
                .select_column(UserRole::role_id);

            Role::query()
                .filter(Role::id.is_in(roles))
                .order_by(Role::name)
                .get()
                .await
        }
    }

    fn assign_role(&self, role: &Role) -> impl Future<Output = laravel::Result<()>> + Send {
        async move {
            let user_id = self.permission_holder_id();

            UserRole::first_or_create(
                UserRole::user_id.eq(user_id) & UserRole::role_id.eq(role.id),
                create!(UserRole {
                    user_id,
                    role_id: role.id
                }),
            )
            .await?;

            holdings::forget(user_id).await;

            Ok(())
        }
    }

    fn remove_role(&self, role: &Role) -> impl Future<Output = laravel::Result<()>> + Send {
        async move {
            let user_id = self.permission_holder_id();

            UserRole::query()
                .filter(UserRole::user_id.eq(user_id) & UserRole::role_id.eq(role.id))
                .delete()
                .await?;

            holdings::forget(user_id).await;

            Ok(())
        }
    }

    /// Replace the user's roles with exactly these, all or nothing.
    fn sync_roles(&self, roles: &[Role]) -> impl Future<Output = laravel::Result<()>> + Send {
        async move {
            let user_id = self.permission_holder_id();

            db::transaction(async |_| {
                UserRole::query().filter(UserRole::user_id.eq(user_id)).delete().await?;

                let role_ids: BTreeSet<i64> = roles.iter().map(|role| role.id).collect();

                for role_id in role_ids {
                    create!(UserRole { user_id, role_id }).await?;
                }

                Ok(())
            })
            .await?;

            holdings::forget(user_id).await;

            Ok(())
        }
    }

    fn give_permission(&self, permission: &Permission) -> impl Future<Output = laravel::Result<()>> + Send {
        async move {
            let user_id = self.permission_holder_id();

            UserPermission::first_or_create(
                UserPermission::user_id.eq(user_id) & UserPermission::permission.eq(permission.name),
                create!(UserPermission {
                    user_id,
                    permission: permission.name,
                }),
            )
            .await?;

            holdings::forget(user_id).await;

            Ok(())
        }
    }

    fn revoke_permission(&self, permission: &Permission) -> impl Future<Output = laravel::Result<()>> + Send {
        async move {
            let user_id = self.permission_holder_id();

            UserPermission::query()
                .filter(UserPermission::user_id.eq(user_id) & UserPermission::permission.eq(permission.name))
                .delete()
                .await?;

            holdings::forget(user_id).await;

            Ok(())
        }
    }

    /// Replace the user's direct permissions with exactly these, all or nothing.
    fn sync_permissions(&self, permissions: &[Permission]) -> impl Future<Output = laravel::Result<()>> + Send {
        async move {
            let user_id = self.permission_holder_id();

            db::transaction(async |_| {
                UserPermission::query()
                    .filter(UserPermission::user_id.eq(user_id))
                    .delete()
                    .await?;

                let names: BTreeSet<&str> = permissions.iter().map(|permission| permission.name).collect();

                for permission in names {
                    create!(UserPermission { user_id, permission }).await?;
                }

                Ok(())
            })
            .await?;

            holdings::forget(user_id).await;

            Ok(())
        }
    }
}
