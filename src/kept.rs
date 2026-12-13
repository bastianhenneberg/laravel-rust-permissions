//! Permissions that nobody can take from themselves.

use laravel::validation::invalid;

use crate::actor::Actor;
use crate::holdings;
use crate::messages::KEPT_FOR_SELF;
use crate::{HasPermissions, Permission};

/// The permissions [`keep_for_self`](crate::PermissionsServiceProvider::keep_for_self) set up, for an
/// application's own pages that change what someone holds. Resolve it from the container:
///
/// ```no_run
/// # #[laravel::model::model]
/// # #[derive(laravel::auth::Authenticatable)]
/// # pub struct User {
/// #     pub id: i64,
/// #     #[auth(username)]
/// #     pub name: String,
/// #     #[serde(skip)]
/// #     pub password: laravel::hash::PasswordHash,
/// #     #[serde(skip)]
/// #     pub remember_token: Option<laravel::auth::RememberToken>,
/// #     #[default]
/// #     pub is_super_admin: bool,
/// # }
/// # impl laravel_rust_permissions::HasPermissions for User {
/// #     fn permission_holder_id(&self) -> i64 { self.id }
/// # }
/// # use laravel_rust_permissions::{HasPermissions, KeptForSelf, Role};
/// # async fn example(me: User, roles: Vec<Role>) -> laravel::Result<()> {
/// let kept = laravel::resolve::<KeptForSelf>().await?;
/// let before = kept.held_by(&me).await?;
/// me.sync_roles(&roles).await?;
/// kept.ensure_still_held_by(&me, &before).await?;
/// # Ok(())
/// # }
/// # fn main() {}
/// ```
///
/// Run both calls and the change between them in one transaction, so a refused change is undone.
#[derive(Clone, Debug, Default)]
pub struct KeptForSelf {
    permissions: Vec<Permission>,
}

impl KeptForSelf {
    pub(crate) fn new(permissions: Vec<Permission>) -> Self {
        Self { permissions }
    }

    /// The kept permissions `user` holds right now. Empty for a super admin, who holds everything
    /// whatever the roles say.
    ///
    /// # Errors
    ///
    /// Fails when the user's permissions can't be read.
    pub async fn held_by(&self, user: &impl HasPermissions) -> laravel::Result<Vec<Permission>> {
        self.held_for(Actor::of(user)).await
    }

    /// Fails under `permissions` with [`KEPT_FOR_SELF`] when `user` lost one of what they held `before`.
    /// A refusal also forgets what the request remembered of `user`'s permissions, as the transaction
    /// it's in is undone, and a later check in the same request reads them afresh.
    ///
    /// # Errors
    ///
    /// The validation error above, or when the user's permissions can't be read.
    pub async fn ensure_still_held_by(&self, user: &impl HasPermissions, before: &[Permission]) -> laravel::Result<()> {
        self.ensure_still_held_for(Actor::of(user), before).await
    }

    pub(crate) async fn ensure_still_held_for(&self, actor: Actor, before: &[Permission]) -> laravel::Result<()> {
        let kept = ensure_kept(before, &self.held_for(actor).await?);
        if kept.is_err()
            && let Actor::Holder(key) = actor
        {
            holdings::forget(key).await;
        }

        kept
    }

    pub(crate) async fn held_for(&self, actor: Actor) -> laravel::Result<Vec<Permission>> {
        let Actor::Holder(key) = actor else {
            return Ok(Vec::new());
        };

        let held = holdings::of(key).await?;

        Ok(self
            .permissions
            .iter()
            .filter(|permission| held.granted.contains(*permission))
            .copied()
            .collect())
    }
}

fn ensure_kept(before: &[Permission], now: &[Permission]) -> laravel::Result<()> {
    if before.iter().any(|permission| !now.contains(permission)) {
        invalid!(permissions => KEPT_FOR_SELF);
    }

    Ok(())
}
