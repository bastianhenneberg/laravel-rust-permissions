//! The package's pages for the application's menu, as data: where they show up is the application's decision.

use laravel::feature::Feature;
use laravel::prelude::*;
use serde::Serialize;

/// A page of the package an application may list in its menu.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MenuItem {
    /// The key of its name in the package's wording, such as `permissions.roles.title`.
    pub label: &'static str,
    /// Where it is, as the application mounted [`routes`](crate::routes).
    pub href: String,
    /// The flag that has to be on for the page to answer: [`administration`](crate::administration)'s name.
    pub flag: &'static str,
}

/// The pages of the package, in menu order. Who may open them is the application's to check, with the permission it
/// guards [`routes`](crate::routes) with.
///
/// # Errors
///
/// When [`routes`](crate::routes) aren't mounted.
pub fn menu() -> laravel::Result<Vec<MenuItem>> {
    Ok(vec![MenuItem {
        label: "permissions.roles.title",
        href: route!(crate::roles::index)?,
        flag: <crate::administration as Feature>::NAME,
    }])
}
