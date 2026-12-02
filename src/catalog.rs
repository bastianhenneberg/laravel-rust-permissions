use serde::Serialize;

use crate::Permission;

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
    pub fn find(&self, name: &str) -> Option<Permission> {
        self.groups
            .iter()
            .flat_map(|group| group.permissions)
            .find(|permission| permission.name == name)
            .copied()
    }
}
