use std::collections::{BTreeMap, BTreeSet};

use laravel::validation::invalid;
use serde::Serialize;

use crate::Permission;

/// The error when a form names a permission the application doesn't declare. Translate it by this text.
pub const UNDECLARED: &str = "The selected permission does not exist.";

/// Every permission the application declares, grouped the way the interface shows them.
#[derive(Debug, Clone, Default)]
pub struct Catalog {
    groups: Vec<PermissionGroup>,
    by_name: BTreeMap<&'static str, Permission>,
}

/// Permissions that belong together, usually those of one module.
#[derive(Debug, Clone, Copy, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub struct PermissionGroup {
    label: &'static str,
    permissions: &'static [Permission],
}

impl PermissionGroup {
    /// A group under this heading, with its permissions in the order the interface lists them.
    ///
    /// ```
    /// use laravel_rust_permissions::{Permission, PermissionGroup, permission};
    ///
    /// const VIEW_CONTACTS: Permission = permission!("crm.contacts.view");
    /// const CRM: PermissionGroup = PermissionGroup::new("permissions.groups.crm", &[VIEW_CONTACTS]);
    /// ```
    #[must_use]
    pub const fn new(label: &'static str, permissions: &'static [Permission]) -> Self {
        Self { label, permissions }
    }

    /// The heading people see, such as "CRM", or the key of its translation.
    #[must_use]
    pub const fn label(&self) -> &'static str {
        self.label
    }

    /// The group's permissions, in the order the interface lists them.
    #[must_use]
    pub const fn permissions(&self) -> &'static [Permission] {
        self.permissions
    }
}

impl Catalog {
    /// A catalog of these groups. The application doesn't start while two of their permissions share a name.
    pub fn new(groups: impl IntoIterator<Item = PermissionGroup>) -> Self {
        let groups: Vec<PermissionGroup> = groups.into_iter().collect();
        let by_name = groups
            .iter()
            .flat_map(|group| group.permissions)
            .map(|permission| (permission.name(), *permission))
            .collect();

        Self { groups, by_name }
    }

    /// The groups, in the order they were given.
    #[must_use]
    pub fn groups(&self) -> &[PermissionGroup] {
        &self.groups
    }

    /// Every declared permission, in the order the interface lists them.
    pub(crate) fn all(&self) -> impl Iterator<Item = Permission> + '_ {
        self.groups.iter().flat_map(|group| group.permissions).copied()
    }

    /// The names of every declared permission, in the order the interface lists them.
    pub(crate) fn names(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.all().map(|permission| permission.name())
    }

    fn find(&self, name: &str) -> Option<Permission> {
        self.by_name.get(name).copied()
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

    /// The declared permissions among these names, as the database stores them. A name no module declares any more
    /// grants nothing, so it is left out.
    pub(crate) fn declared<'a>(&self, names: impl IntoIterator<Item = &'a str>) -> BTreeSet<Permission> {
        names.into_iter().filter_map(|name| self.find(name)).collect()
    }

    pub(crate) fn ensure_names_unique(&self) -> laravel::Result<()> {
        let mut names = BTreeSet::new();
        if let Some(twice) = self.names().find(|name| !names.insert(*name)) {
            return Err(laravel::Error::msg(format!(
                "The permission `{twice}` is declared twice in the catalog."
            )));
        }

        Ok(())
    }
}
