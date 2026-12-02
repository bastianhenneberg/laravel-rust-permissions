//! Permissions that nobody can take from themselves through the role pages.

use std::future::Future;
use std::pin::Pin;

use laravel::auth::Authenticatable;
use laravel::http::Request;
use laravel::validation::invalid;

use crate::{HasPermissions, Permission, holdings};

/// The error when saving or deleting a role would take a kept permission from the person doing it.
/// Translate it by this text.
pub const KEPT_FOR_SELF: &str = "You cannot take this permission from yourself.";

type Actor<'a> = Pin<Box<dyn Future<Output = laravel::Result<Option<(i64, bool)>>> + Send + 'a>>;

/// What [`keep_for_self`](crate::PermissionsServiceProvider::keep_for_self) set up.
#[derive(Clone, Default)]
pub(crate) struct KeptForSelf {
    permissions: Vec<Permission>,
    actor: Option<for<'a> fn(&'a Request) -> Actor<'a>>,
}

impl KeptForSelf {
    pub(crate) fn new<U>(permissions: Vec<Permission>) -> Self
    where
        U: Authenticatable + HasPermissions + Send + 'static,
    {
        Self {
            permissions,
            actor: Some(actor::<U>),
        }
    }

    /// The kept permissions the request's user holds right now. Empty for a guest and for a super
    /// admin, who holds everything whatever the roles say.
    pub(crate) async fn held(&self, request: &Request) -> laravel::Result<Vec<Permission>> {
        let Some(actor) = self.actor else {
            return Ok(Vec::new());
        };
        let Some((id, false)) = actor(request).await? else {
            return Ok(Vec::new());
        };

        let held = holdings::of(id).await?;

        Ok(self
            .permissions
            .iter()
            .filter(|permission| held.contains(permission.name))
            .copied()
            .collect())
    }

    /// Fails under `permissions` when the request's user lost one of what they held before.
    pub(crate) async fn ensure_still_held(&self, request: &Request, before: &[Permission]) -> laravel::Result<()> {
        let now = self.held(request).await?;

        if before.iter().any(|permission| !now.contains(permission)) {
            invalid!(permissions => KEPT_FOR_SELF);
        }

        Ok(())
    }
}

fn actor<U>(request: &Request) -> Actor<'_>
where
    U: Authenticatable + HasPermissions + Send + 'static,
{
    Box::pin(async move {
        Ok(request
            .user::<U>()
            .await?
            .map(|user| (user.permission_holder_id(), user.is_super_admin())))
    })
}
