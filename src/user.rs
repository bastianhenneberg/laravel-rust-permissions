use std::collections::BTreeSet;
use std::future::Future;

use laravel::db;
use laravel::model::{create, model};

use crate::{Permission, Role, holdings};

#[model]
pub(crate) struct UserRole {
    pub(crate) id: i64,
    pub(crate) user_id: i64,
    pub(crate) role_id: i64,
}

#[model]
pub(crate) struct UserPermission {
    pub(crate) id: i64,
    pub(crate) user_id: i64,
    pub(crate) permission: String,
}

/// Implemented by the application's user model to hold roles and permissions.
///
/// Every method that reads remembers the user's permissions for the rest of the request, and every
/// method that writes forgets them again, so a change is seen right away. Reading methods fail when
/// the database can't be read, writing methods when it can't be written.
pub trait HasPermissions: Sync {
    /// The user's key in the `users` table.
    fn permission_holder_id(&self) -> i64;

    /// A super admin holds every permission, whatever their roles say.
    fn is_super_admin(&self) -> bool {
        false
    }

    /// Whether the user holds the permission.
    fn has_permission(&self, permission: &Permission) -> impl Future<Output = laravel::Result<bool>> + Send {
        self.has_any_permission(std::slice::from_ref(permission))
    }

    /// Whether the user holds at least one of the permissions.
    fn has_any_permission(&self, permissions: &[Permission]) -> impl Future<Output = laravel::Result<bool>> + Send {
        async move {
            if self.is_super_admin() {
                return Ok(true);
            }

            let held = holdings::of(self.permission_holder_id()).await?;

            Ok(permissions.iter().any(|permission| held.contains(permission.name)))
        }
    }

    /// Whether the user holds every one of the permissions.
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

    /// The names of the permissions given to the user directly, without those of their roles, sorted.
    fn direct_permissions(&self) -> impl Future<Output = laravel::Result<Vec<String>>> + Send {
        async move {
            UserPermission::query()
                .filter(UserPermission::user_id.eq(self.permission_holder_id()))
                .order_by(UserPermission::permission)
                .pluck(UserPermission::permission)
                .await
        }
    }

    /// The user's roles, sorted by name.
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

    /// Give the user a role. Assigning twice keeps one entry.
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

    /// Take a role from the user.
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

    /// Give the user a permission directly, besides their roles. Giving twice keeps one entry.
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

    /// Take a directly given permission from the user. Their roles stay untouched.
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
