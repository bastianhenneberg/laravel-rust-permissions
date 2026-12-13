//! The package's pages for the application's menu, as data: where they show up is the application's decision.

use laravel::feature::{self, Feature};
use laravel::prelude::*;
use laravel_rust_support::MenuItem;

/// The pages of the package, in menu order.
///
/// Show them to whom [`may_manage_roles`](crate::RoleManager::may_manage_roles) says yes: everyone else gets `404`
/// there. None while the package is [switched off](crate::administration).
///
/// # Errors
///
/// When the switch can't be read, or [`routes`](crate::routes) aren't mounted.
pub async fn menu() -> laravel::Result<Vec<MenuItem>> {
    if !feature::active(crate::administration).await? {
        return Ok(Vec::new());
    }

    Ok(vec![MenuItem::new(
        "permissions.roles.title",
        route!(crate::roles::index)?,
        <crate::administration as Feature>::NAME,
    )])
}
