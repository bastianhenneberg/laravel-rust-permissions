use std::collections::HashMap;

use serde::Serialize;

use crate::role::RolePermission;
use crate::{Catalog, HasPermissions, PermissionGroup, Role};

/// What the form for one user's roles and direct permissions needs, ready to pass as a page prop.
#[derive(Debug, Serialize)]
pub struct Access {
    roles: Vec<RoleChoice>,
    assigned: Vec<i64>,
    direct: Vec<String>,
    groups: Vec<PermissionGroup>,
}

#[derive(Debug, Serialize)]
struct RoleChoice {
    id: i64,
    name: String,
    permissions: Vec<String>,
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
                    catalog.names().map(str::to_owned).collect()
                } else {
                    granted.remove(&role.id).unwrap_or_default()
                },
                id: role.id,
                name: role.name,
            })
            .collect();

        let (assigned, direct) = match user {
            Some(user) => (
                user.roles().await?.iter().map(|role| role.id).collect(),
                user.direct_permissions().await?,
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
