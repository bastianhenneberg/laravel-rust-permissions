use std::collections::HashMap;

use serde::Serialize;

use crate::role::RolePermission;
use crate::{Catalog, HasPermissions, Permission, PermissionGroup, Role};

/// What the form for one user's roles and direct permissions needs, ready to pass as a page prop.
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(rename = "UserAccess"))]
pub struct Access {
    roles: Vec<RoleChoice>,
    assigned: Vec<i64>,
    direct: Vec<&'static str>,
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
    /// # Errors
    ///
    /// Fails when the database can't be read.
    pub async fn of(user: Option<&(impl HasPermissions + ?Sized)>, catalog: &Catalog) -> laravel::Result<Self> {
        let mut granted: HashMap<i64, Vec<String>> = HashMap::new();

        for grant in RolePermission::query().get().await? {
            granted.entry(grant.role_id).or_default().push(grant.permission);
        }

        let roles = Role::query()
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

        let (assigned, direct) = match user {
            Some(user) => (
                user.roles().await?.iter().map(|role| role.id).collect(),
                user.direct_permissions().await?.iter().map(Permission::name).collect(),
            ),
            None => (Vec::new(), Vec::new()),
        };

        Ok(Self {
            roles,
            assigned,
            direct,
            groups: catalog.groups().to_vec(),
        })
    }
}
