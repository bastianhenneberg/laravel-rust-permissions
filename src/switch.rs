//! The package's one switch: whether the pages for managing roles answer.

use laravel::feature::{RequireFeature, flag};

/// The switch for the pages that manage roles, stored application-wide under `permissions`, on unless switched off.
///
/// Off, every route of [`routes`](crate::routes) answers `404`, as a path that doesn't exist, and [`menu`](crate::menu)
/// lists nothing; the roles stay as they are, and are there again once it is back on. Checking permissions
/// is not affected: [`RequirePermission`](crate::RequirePermission), [`HasPermissions`](crate::HasPermissions) and
/// the roles people hold work either way.
///
/// ```no_run
/// # async fn example() -> laravel::Result<()> {
/// use laravel::feature;
///
/// feature::deactivate(laravel_rust_permissions::administration).await?;
/// # Ok(())
/// # }
/// # fn main() {}
/// ```
#[flag(name = "permissions")]
pub fn administration() -> bool {
    true
}

/// Lets the package's routes answer while [`administration`] is on, and `404` otherwise.
pub(crate) fn while_switched_on() -> RequireFeature<administration> {
    RequireFeature::new(administration).otherwise(async || laravel::abort(404))
}
