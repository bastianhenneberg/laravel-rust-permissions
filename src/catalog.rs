use laravel::validation::invalid;
use serde::Serialize;

use crate::Permission;

/// The error when a form names a permission the application doesn't declare. Translate it by this text.
pub const UNDECLARED: &str = "The selected permission does not exist.";

/// Every permission the application declares, grouped the way the interface shows them.
#[derive(Debug, Clone, Default)]
pub struct Catalog {
    groups: Vec<PermissionGroup>,
}

/// Permissions that belong together, usually those of one module.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct PermissionGroup {
    /// The heading people see, such as "CRM", or the key of its translation.
    pub label: &'static str,
    /// The group's permissions, in the order the interface lists them.
    pub permissions: &'static [Permission],
}

impl Catalog {
    /// A catalog of these groups.
    pub fn new(groups: impl IntoIterator<Item = PermissionGroup>) -> Self {
        Self {
            groups: groups.into_iter().collect(),
        }
    }

    /// The groups, in the order they were given.
    #[must_use]
    pub fn groups(&self) -> &[PermissionGroup] {
        &self.groups
    }

    /// The declared permission with this name, if there is one.
    #[must_use]
    pub(crate) fn find(&self, name: &str) -> Option<Permission> {
        self.groups
            .iter()
            .flat_map(|group| group.permissions)
            .find(|permission| permission.name == name)
            .copied()
    }

    /// The names of every declared permission, in the order the interface lists them.
    pub(crate) fn names(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.groups
            .iter()
            .flat_map(|group| group.permissions)
            .map(|permission| permission.name)
    }

    /// The declared permissions with these names, as a form submits them under `permissions`.
    ///
    /// # Errors
    ///
    /// A validation error on `permissions` when a name isn't declared, such as one removed from the code.
    pub fn permissions(&self, names: &[String]) -> laravel::Result<Vec<Permission>> {
        let mut permissions = Vec::with_capacity(names.len());

        for name in names {
            let Some(permission) = self.find(name) else {
                invalid!(permissions => UNDECLARED);
            };

            permissions.push(permission);
        }

        Ok(permissions)
    }
}
