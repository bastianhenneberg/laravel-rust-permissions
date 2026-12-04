//! The package's one switch: whether the pages for managing roles answer.

use laravel::feature::{self, flag};
use laravel::http::{Middleware, Next, Request, Response};

/// The switch for the pages that manage roles, stored application-wide under `permissions`, on unless switched off.
///
/// Off, every route of [`routes`](crate::routes) answers `404`, as a path that doesn't exist. Checking permissions
/// is not affected: [`RequirePermission`](crate::RequirePermission), [`HasPermissions`](crate::HasPermissions) and
/// the roles people hold work either way.
///
/// ```ignore
/// use laravel::feature;
///
/// feature::deactivate(laravel_rust_permissions::administration).await?;
/// ```
#[flag(name = "permissions")]
pub fn administration() -> bool {
    true
}

#[derive(Debug)]
pub(crate) struct WhileSwitchedOn;

impl Middleware for WhileSwitchedOn {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        laravel::abort_unless(feature::active(administration).await?, 404)?;

        Ok(next.run(request).await)
    }
}
