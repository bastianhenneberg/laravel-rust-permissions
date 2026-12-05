//! The password of whoever changes what people may do through a role, checked by the application.

use std::pin::Pin;
use std::sync::Arc;

use laravel::hash::Password;
use laravel::http::Request;
use laravel::validation::invalid;

/// The error on `current_password` when the role routes change what people may do without the password of whoever
/// changes it. Translate it by this text.
pub const PASSWORD_REQUIRED: &str = "Confirm changes to access with your password.";

/// Why the role routes refuse to change a role someone holds when the application never said how to check a password.
const CONFIRMATION_MISSING: &str = "Changing a role someone holds needs the application's password check: register \
                                    PermissionsServiceProvider::new::<User>(catalog).confirm_passwords_with(..).";

/// How the application checks the password of whoever sends a request.
///
/// The role routes ask for it before they change what anyone may do: the permissions of a role someone holds, or
/// deleting it. So a stranger at an open screen hands out nothing.
///
/// The application knows its users and how often someone may guess, so the check is its own:
///
/// ```ignore
/// struct CurrentPassword;
///
/// impl PasswordConfirmation for CurrentPassword {
///     async fn confirm(&self, request: &Request, password: &Password) -> laravel::Result<()> {
///         let user = request.user::<User>().await?.or_abort(401)?;
///         current_password::check(&user, password).await
///     }
/// }
///
/// PermissionsServiceProvider::new::<User>(catalog)
///     .keep_for_self([MANAGE_ROLES])
///     .confirm_passwords_with(CurrentPassword)
/// ```
pub trait PasswordConfirmation: Send + Sync + 'static {
    /// Succeeds when `password` is the password of whoever sends `request`.
    ///
    /// # Errors
    ///
    /// A validation error on `current_password` when it isn't, or when there were too many wrong guesses.
    fn confirm(&self, request: &Request, password: &Password) -> impl Future<Output = laravel::Result<()>> + Send;
}

type Confirming<'a> = Pin<Box<dyn Future<Output = laravel::Result<()>> + Send + 'a>>;

/// A [`PasswordConfirmation`] behind a pointer, whatever its type.
trait AnyConfirmation: Send + Sync {
    fn confirm<'a>(&'a self, request: &'a Request, password: &'a Password) -> Confirming<'a>;
}

impl<C: PasswordConfirmation> AnyConfirmation for C {
    fn confirm<'a>(&'a self, request: &'a Request, password: &'a Password) -> Confirming<'a> {
        Box::pin(PasswordConfirmation::confirm(self, request, password))
    }
}

/// The application's password check, as [`confirm_passwords_with`](crate::PermissionsServiceProvider::confirm_passwords_with)
/// set it.
#[derive(Clone, Default)]
pub(crate) struct Passwords(Option<Arc<dyn AnyConfirmation>>);

impl std::fmt::Debug for Passwords {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Passwords").field(&self.0.is_some()).finish()
    }
}

impl Passwords {
    pub(crate) fn new(confirmation: impl PasswordConfirmation) -> Self {
        Self(Some(Arc::new(confirmation)))
    }

    /// Fails on `current_password` unless `password` is given and the application accepts it.
    pub(crate) async fn confirm(&self, request: &Request, password: Option<&Password>) -> laravel::Result<()> {
        let (Some(confirmation), Some(password)) = (&self.0, password) else {
            return self.require();
        };

        confirmation.confirm(request, password).await
    }

    /// Fails as [`confirm`](Self::confirm) does without a password: for a change that turns out to need one only
    /// after the password was looked at.
    pub(crate) fn require(&self) -> laravel::Result<()> {
        if self.0.is_none() {
            return Err(laravel::Error::msg(CONFIRMATION_MISSING));
        }

        invalid!(current_password => PASSWORD_REQUIRED);
    }
}
