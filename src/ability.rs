use laravel::auth::Ability;

use crate::{HasPermissions, Permission};

/// Tells the framework's [`Ability`] for a [`Permission`] apart from those for functions. Never named.
#[doc(hidden)]
#[derive(Debug)]
#[non_exhaustive]
pub enum HeldPermission {}

/// A permission is an ability of the framework: `request.authorize::<User, _, _>(VIEW_CONTACTS, ()).await?`,
/// `request.can::<User, _, _>(VIEW_CONTACTS, ())` and `user.can(VIEW_CONTACTS, ())` ask whether the user
/// holds it, with the permissions read once per request. A guest doesn't, and `authorize` answers `403`.
impl<U: HasPermissions> Ability<U, (), HeldPermission> for Permission {
    async fn check(self, user: Option<&U>, (): ()) -> laravel::Result<laravel::auth::Access> {
        match user {
            Some(user) => Ok(user.has_permission(&self).await?.into()),
            None => Ok(false.into()),
        }
    }
}
