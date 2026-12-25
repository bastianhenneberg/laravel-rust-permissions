use std::collections::{BTreeMap, BTreeSet};

use laravel::lang;
use laravel::validation::invalid;
use serde::Serialize;

use crate::messages::UNDECLARED;
use crate::{Permission, Text};

/// Every permission the application declares, grouped the way the interface shows them.
#[derive(Debug, Clone, Default)]
pub struct Catalog {
    groups: Vec<PermissionGroup>,
    by_name: BTreeMap<&'static str, Permission>,
    switched_off: Vec<PermissionGroup>,
}

/// Permissions that belong together, usually those of one module.
#[derive(Debug, Clone, Copy, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub struct PermissionGroup {
    #[cfg_attr(feature = "typescript", ts(type = "string"))]
    label: Text,
    permissions: &'static [Permission],
}

impl PermissionGroup {
    /// A group under this heading, with its permissions in the order the interface lists them.
    ///
    /// ```
    /// use laravel_rust_permissions::{Permission, PermissionGroup, text};
    ///
    /// const VIEW_CONTACTS: Permission = Permission::new("crm.contacts.view", text!("View contacts"));
    /// const CRM: PermissionGroup = PermissionGroup::new(text!("CRM"), &[VIEW_CONTACTS]);
    /// ```
    #[must_use]
    pub const fn new(label: Text, permissions: &'static [Permission]) -> Self {
        Self { label, permissions }
    }

    /// The heading people see, such as "CRM", in English: the key of its translation.
    #[must_use]
    pub const fn label(&self) -> Text {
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

        Self {
            groups,
            by_name,
            switched_off: Vec::new(),
        }
    }

    /// The catalog with these groups declared but switched off, such as those of a module that is off right now. They
    /// grant nothing, and no form offers them; but saving a role or someone's permissions keeps them where they are
    /// stored, so they grant again once the catalog has them among its groups. Giving and taking count them all the
    /// same: only who holds one gives a role that stores it, deletes such a role, or changes someone who holds it. A
    /// permission no group declares, on or off, goes with the next save.
    ///
    /// ```
    /// use laravel_rust_permissions::{Catalog, Permission, PermissionGroup, text};
    ///
    /// const VIEW_CONTACTS: Permission = Permission::new("crm.contacts.view", text!("View contacts"));
    /// const SEND_INVOICES: Permission = Permission::new("invoices.send", text!("Send invoices"));
    /// const CRM: PermissionGroup = PermissionGroup::new(text!("CRM"), &[VIEW_CONTACTS]);
    /// const INVOICES: PermissionGroup = PermissionGroup::new(text!("Invoices"), &[SEND_INVOICES]);
    ///
    /// let catalog = Catalog::new([CRM]).switched_off([INVOICES]);
    /// ```
    #[must_use]
    pub fn switched_off(mut self, groups: impl IntoIterator<Item = PermissionGroup>) -> Self {
        self.switched_off.extend(groups);
        self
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

    /// The permissions of the switched-off groups, in the order they were given.
    pub(crate) fn all_switched_off(&self) -> impl Iterator<Item = Permission> + '_ {
        self.switched_off.iter().flat_map(|group| group.permissions).copied()
    }

    /// Every permission a group declares, on or off: what a system role grants once every group is on.
    pub(crate) fn all_with_switched_off(&self) -> impl Iterator<Item = Permission> + '_ {
        self.all().chain(self.all_switched_off())
    }

    /// The names of the switched-off groups' permissions.
    pub(crate) fn switched_off_names(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.all_switched_off().map(|permission| permission.name())
    }

    /// The names a save that grants `granted` leaves stored: those of the switched-off groups it doesn't grant anew.
    pub(crate) fn kept_beside(&self, granted: &BTreeSet<&str>) -> Vec<&'static str> {
        self.switched_off_names()
            .filter(|name| !granted.contains(name))
            .collect()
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
                invalid!(permissions => lang::get!(UNDECLARED));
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

    /// The permissions of switched-off groups among these names, as the database stores them: they grant nothing
    /// now, and again once their group is on.
    pub(crate) fn switched_off_among<'a>(&self, names: impl IntoIterator<Item = &'a str>) -> BTreeSet<Permission> {
        let names: BTreeSet<&str> = names.into_iter().collect();

        self.all_switched_off()
            .filter(|permission| names.contains(permission.name()))
            .collect()
    }

    /// The permissions among these names that grant now or once their group is on: what giving and taking compare.
    pub(crate) fn declared_or_switched_off<'a>(
        &self,
        names: impl IntoIterator<Item = &'a str> + Clone,
    ) -> BTreeSet<Permission> {
        let mut permissions = self.declared(names.clone());
        permissions.extend(self.switched_off_among(names));

        permissions
    }

    pub(crate) fn ensure_names_unique(&self) -> laravel::Result<()> {
        let mut names = BTreeSet::new();
        if let Some(twice) = self
            .names()
            .chain(self.switched_off_names())
            .find(|name| !names.insert(*name))
        {
            return Err(laravel::Error::msg(format!(
                "The permission `{twice}` is declared twice in the catalog."
            )));
        }

        Ok(())
    }
}
