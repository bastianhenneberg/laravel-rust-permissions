use std::collections::{BTreeSet, HashMap};

use laravel::db;
use laravel::model::{create, model};
use laravel::time::Timestamp;

use crate::user::UserRole;
use crate::{Permission, holdings};

/// A named bundle of permissions, such as "Sales", that users are given.
#[model]
pub struct Role {
    /// The role's key.
    pub id: i64,
    /// The unique name people see.
    pub name: String,
    /// A system role, such as an application's "Administrator", grants every permission of the
    /// [`Catalog`](crate::Catalog), read from the code on each request, so permissions of new modules
    /// come with it. The role pages show it locked: it can't be renamed, changed or deleted there,
    /// but is given to users like any other. Only the application marks a role as a system role,
    /// when it creates it; its own permission entries are ignored.
    #[default]
    pub is_system: bool,
    /// When the role was created.
    pub created_at: Timestamp,
    /// When the role last changed.
    pub updated_at: Timestamp,
}

#[model]
pub(crate) struct RolePermission {
    pub(crate) id: i64,
    pub(crate) role_id: i64,
    pub(crate) permission: String,
}

impl Role {
    /// Give the role a permission, and so everyone who holds the role. Granting twice keeps one entry.
    ///
    /// # Errors
    ///
    /// Fails when the database can't be written.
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

    /// Take a permission from the role, and so from everyone who holds it only through this role.
    ///
    /// # Errors
    ///
    /// Fails when the database can't be written.
    pub async fn revoke(&self, permission: &Permission) -> laravel::Result<()> {
        RolePermission::query()
            .filter(RolePermission::role_id.eq(self.id) & RolePermission::permission.eq(permission.name))
            .delete()
            .await?;

        holdings::forget_everyone().await;

        Ok(())
    }

    /// Replace the role's permissions with exactly these, all or nothing.
    ///
    /// # Errors
    ///
    /// Fails when the database can't be written; the role then keeps its previous permissions.
    pub async fn sync_permissions(&self, permissions: &[Permission]) -> laravel::Result<()> {
        db::transaction(async |_| {
            RolePermission::query()
                .filter(RolePermission::role_id.eq(self.id))
                .delete()
                .await?;

            let names: BTreeSet<&str> = permissions.iter().map(|permission| permission.name).collect();

            for permission in names {
                create!(RolePermission {
                    role_id: self.id,
                    permission,
                })
                .await?;
            }

            Ok(())
        })
        .await?;

        holdings::forget_everyone().await;

        Ok(())
    }

    /// The roles of each of these users by the user's key, each list sorted by name; a user without
    /// roles has no entry. Two queries however many users, for a list of users with their roles.
    ///
    /// # Errors
    ///
    /// Fails when the database can't be read.
    pub async fn of_users(user_ids: &[i64]) -> laravel::Result<HashMap<i64, Vec<Self>>> {
        let held = UserRole::query()
            .filter(UserRole::user_id.is_in(user_ids.to_vec()))
            .get()
            .await?;
        let roles = Self::query()
            .filter(Self::id.is_in(held.iter().map(|pair| pair.role_id).collect::<Vec<_>>()))
            .order_by(Self::name)
            .get()
            .await?;

        let mut by_user: HashMap<i64, Vec<Self>> = HashMap::new();
        for role in roles {
            for pair in held.iter().filter(|pair| pair.role_id == role.id) {
                by_user.entry(pair.user_id).or_default().push(role.clone());
            }
        }

        Ok(by_user)
    }

    /// The names of the permissions stored for the role, sorted. A [system role](Self::is_system)
    /// grants the whole catalog instead.
    ///
    /// # Errors
    ///
    /// Fails when the database can't be read.
    pub async fn permissions(&self) -> laravel::Result<Vec<String>> {
        RolePermission::query()
            .filter(RolePermission::role_id.eq(self.id))
            .order_by(RolePermission::permission)
            .pluck(RolePermission::permission)
            .await
    }
}
