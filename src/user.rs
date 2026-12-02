use std::collections::BTreeSet;
use std::future::Future;

use laravel::model::{create, model};

use crate::{Permission, Role, RolePermission};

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
        async move {
            if self.is_super_admin() {
                return Ok(true);
            }

            Ok(self.permissions().await?.contains(permission.name))
        }
    }

    /// Every permission the user holds, through roles and directly.
    fn permissions(&self) -> impl Future<Output = laravel::Result<BTreeSet<String>>> + Send {
        async move {
            let id = self.permission_holder_id();
            let roles = UserRole::query()
                .filter(UserRole::user_id.eq(id))
                .select_column(UserRole::role_id);

            let through_roles = RolePermission::query()
                .filter(RolePermission::role_id.is_in(roles))
                .pluck(RolePermission::permission)
                .await?;
            let direct = UserPermission::query()
                .filter(UserPermission::user_id.eq(id))
                .pluck(UserPermission::permission)
                .await?;

            Ok(through_roles.into_iter().chain(direct).collect())
        }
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

            Ok(())
        }
    }

    fn remove_role(&self, role: &Role) -> impl Future<Output = laravel::Result<()>> + Send {
        async move {
            UserRole::query()
                .filter(UserRole::user_id.eq(self.permission_holder_id()) & UserRole::role_id.eq(role.id))
                .delete()
                .await?;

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

            Ok(())
        }
    }

    fn revoke_permission(&self, permission: &Permission) -> impl Future<Output = laravel::Result<()>> + Send {
        async move {
            UserPermission::query()
                .filter(
                    UserPermission::user_id.eq(self.permission_holder_id())
                        & UserPermission::permission.eq(permission.name),
                )
                .delete()
                .await?;

            Ok(())
        }
    }
}
