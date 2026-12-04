//! Permissions that nobody can take from themselves.

use std::future::Future;
use std::pin::Pin;

use laravel::auth::Authenticatable;
use laravel::http::Request;
use laravel::validation::invalid;

use crate::holdings::{self, Key};
use crate::{HasPermissions, Permission};

/// The error when a change would take a kept permission from the person making it. Translate it by this text.
pub const KEPT_FOR_SELF: &str = "You cannot take this permission from yourself.";

/// Who holds permissions: their key and whether they are a super admin.
pub(crate) type Holder = (Key, bool);

type Actor<'a> = Pin<Box<dyn Future<Output = laravel::Result<Option<Holder>>> + Send + 'a>>;

/// The permissions [`keep_for_self`](crate::PermissionsServiceProvider::keep_for_self) set up, for an
/// application's own pages that change what someone holds. Resolve it from the container:
///
/// ```ignore
/// let kept = laravel::resolve::<KeptForSelf>().await?;
/// let before = kept.held_by(&me).await?;
/// me.sync_roles(&roles).await?;
/// kept.ensure_still_held_by(&me, &before).await?;
/// ```
///
/// Run both calls and the change between them in one transaction, so a refused change is undone.
#[derive(Clone, Debug, Default)]
pub struct KeptForSelf {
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

    /// The kept permissions `user` holds right now. Empty for a super admin, who holds everything
    /// whatever the roles say.
    ///
    /// # Errors
    ///
    /// Fails when the user's permissions can't be read.
    pub async fn held_by(&self, user: &impl HasPermissions) -> laravel::Result<Vec<Permission>> {
        self.held_for(Some(holder(user))).await
    }

    /// Fails under `permissions` with [`KEPT_FOR_SELF`] when `user` lost one of what they held `before`.
    /// A refusal also forgets what the request remembered of `user`'s permissions, as the transaction
    /// it's in is undone, and a later check in the same request reads them afresh.
    ///
    /// # Errors
    ///
    /// The validation error above, or when the user's permissions can't be read.
    pub async fn ensure_still_held_by(&self, user: &impl HasPermissions, before: &[Permission]) -> laravel::Result<()> {
        self.ensure_still_held_for(Some(holder(user)), before).await
    }

    /// Who sends the request, for the role pages, which don't know the application's user type.
    pub(crate) async fn acting(&self, request: &Request) -> laravel::Result<Option<Holder>> {
        match self.actor {
            Some(actor) => actor(request).await,
            None => Ok(None),
        }
    }

    pub(crate) async fn ensure_still_held_for(
        &self,
        holder: Option<Holder>,
        before: &[Permission],
    ) -> laravel::Result<()> {
        let kept = ensure_kept(before, &self.held_for(holder).await?);
        if kept.is_err()
            && let Some((key, _)) = holder
        {
            holdings::forget(key).await;
        }

        kept
    }

    pub(crate) async fn held_for(&self, holder: Option<Holder>) -> laravel::Result<Vec<Permission>> {
        let Some((key, false)) = holder else {
            return Ok(Vec::new());
        };

        let held = holdings::of(key).await?;

        Ok(self
            .permissions
            .iter()
            .filter(|permission| held.contains(permission.name))
            .copied()
            .collect())
    }
}

pub(crate) fn holder(holder: &impl HasPermissions) -> Holder {
    (holdings::key(holder), holder.is_super_admin())
}

fn ensure_kept(before: &[Permission], now: &[Permission]) -> laravel::Result<()> {
    if before.iter().any(|permission| !now.contains(permission)) {
        invalid!(permissions => KEPT_FOR_SELF);
    }

    Ok(())
}

fn actor<U>(request: &Request) -> Actor<'_>
where
    U: Authenticatable + HasPermissions + Send + 'static,
{
    Box::pin(async move { Ok(request.user::<U>().await?.map(|user| holder(&user))) })
}
