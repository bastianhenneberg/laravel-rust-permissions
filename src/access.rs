use std::collections::HashMap;

use serde::Serialize;

use crate::role::RolePermission;
use crate::user;
use crate::{Catalog, HasPermissions, Permission, PermissionGroup, Role};

/// What the form for one user's roles and direct permissions needs, ready to pass as a page prop.
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(rename = "UserAccess"))]
pub struct Access {
    roles: Vec<RoleChoice>,
    assigned: Vec<i64>,
    direct: Vec<&'static str>,
    switched_off: Vec<Permission>,
    groups: Vec<PermissionGroup>,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(rename = "AccessRole"))]
struct RoleChoice {
    id: i64,
    name: String,
    permissions: Vec<&'static str>,
}

impl Access {
    /// Every role with its permissions, and what this user holds. Without a user, nothing is held yet.
    ///
    /// Besides, the permissions of [switched-off](Catalog::switched_off) groups given to the user directly, for the
    /// form to show: they grant nothing now, and again once their group is on. Saving keeps them.
    ///
    /// # Errors
    ///
    /// Fails when the database can't be read.
    pub async fn of(user: Option<&(impl HasPermissions + ?Sized)>, catalog: &Catalog) -> laravel::Result<Self> {
        let mut granted: HashMap<i64, Vec<String>> = HashMap::new();

        for grant in RolePermission::query().get().await? {
            granted.entry(grant.role_id).or_default().push(grant.permission);
        }

        let roles: Vec<RoleChoice> = Role::query()
            .order_by(Role::name)
            .get()
            .await?
            .into_iter()
            .map(|role| RoleChoice {
                permissions: if role.is_system {
                    catalog.names().collect()
                } else {
                    let names = granted.remove(&role.id).unwrap_or_default();
                    catalog
                        .declared(names.iter().map(String::as_str))
                        .iter()
                        .map(Permission::name)
                        .collect()
                },
                id: role.id,
                name: role.name,
            })
            .collect();

        let (assigned, direct, switched_off) = match user {
            Some(user) => {
                let names = user::direct_permission_names(user).await?;
                let held = Role::ids_of_holders(user.holder_tables(), &[user.permission_holder_id()])
                    .await?
                    .remove(&user.permission_holder_id())
                    .unwrap_or_default();
                (
                    roles
                        .iter()
                        .map(|role| role.id)
                        .filter(|id| held.contains(id))
                        .collect(),
                    catalog
                        .declared(names.iter().map(String::as_str))
                        .iter()
                        .map(Permission::name)
                        .collect(),
                    catalog
                        .switched_off_among(names.iter().map(String::as_str))
                        .into_iter()
                        .collect(),
                )
            }
            None => (Vec::new(), Vec::new(), Vec::new()),
        };

        Ok(Self {
            roles,
            assigned,
            direct,
            switched_off,
            groups: catalog.groups().to_vec(),
        })
    }
}
