use std::marker::PhantomData;

use laravel::OrAbort;
use laravel::auth::{Authenticatable, Authenticate};
use laravel::http::{Middleware, Next, Request, Response};

use crate::{HasPermissions, Permission, RoleManager};

/// Why a [`RequirePermission`] without permissions refuses: `all([])` would let every user through, `any([])` only
/// super admins.
const NO_PERMISSION_NAMED: &str = "RequirePermission needs at least one permission.";

/// Lets a request through only when the user holds the required permissions, otherwise 403.
///
/// A refusal is logged at `DEBUG` under the target `laravel_rust_permissions`, with the holder's key and the
/// permissions the route asks for, to tell why someone doesn't see a page: on where the log level shows it, as in
/// development, off where it doesn't.
///
/// A guest gets the same answer as from `Authenticate`: a redirect to the login page, or a 401. Built without any
/// permission, it lets nobody through: every request fails with a server error that names the mistake.
pub struct RequirePermission<U> {
    permissions: Vec<Permission>,
    needs_all: bool,
    user: PhantomData<fn() -> U>,
}

impl<U> std::fmt::Debug for RequirePermission<U> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RequirePermission")
            .field("permissions", &self.permissions)
            .field("needs_all", &self.needs_all)
            .finish_non_exhaustive()
    }
}

impl<U> RequirePermission<U> {
    /// Exactly this permission.
    #[must_use]
    pub fn new(permission: Permission) -> Self {
        Self::any([permission])
    }

    /// At least one of the permissions.
    pub fn any(permissions: impl IntoIterator<Item = Permission>) -> Self {
        Self {
            permissions: permissions.into_iter().collect(),
            needs_all: false,
            user: PhantomData,
        }
    }

    /// Every one of the permissions.
    pub fn all(permissions: impl IntoIterator<Item = Permission>) -> Self {
        Self {
            needs_all: true,
            ..Self::any(permissions)
        }
    }
}

impl<U> Middleware for RequirePermission<U>
where
    U: Authenticatable + HasPermissions + Send + 'static,
{
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        if self.permissions.is_empty() {
            return Err(laravel::Error::msg(NO_PERMISSION_NAMED));
        }
        let Some(user) = request.user::<U>().await? else {
            return Authenticate.handle(request, next).await;
        };

        let allowed = if self.needs_all {
            user.has_all_permissions(&self.permissions).await?
        } else {
            user.has_any_permission(&self.permissions).await?
        };

        if !allowed {
            tracing::debug!(
                holder = user.permission_holder_id(),
                permissions = ?self.permissions.iter().map(Permission::name).collect::<Vec<_>>(),
                needs_all = self.needs_all,
                "Refused: the user lacks the permission"
            );
            laravel::abort!(403);
        }

        Ok(next.run(request).await)
    }
}

/// Lets only someone who may manage roles through, before a role route reads its input: `404` for everyone else.
/// Behind the framework's `Authenticate`, which sends a guest to the login.
pub(crate) struct MayManageRoles<U>(PhantomData<fn() -> U>);

impl<U> MayManageRoles<U> {
    pub(crate) fn new() -> Self {
        Self(PhantomData)
    }
}

impl<U: RoleManager> Middleware for MayManageRoles<U> {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        let user = request.user::<U>().await?.or_abort(404)?;
        laravel::abort_unless(user.may_manage_roles().await?, 404)?;

        Ok(next.run(request).await)
    }
}
