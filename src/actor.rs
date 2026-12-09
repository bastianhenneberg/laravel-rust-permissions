//! Who changes roles and what they hold: the operator at the console, a super admin, or a holder, who hands out and
//! takes away no more than they hold.

use std::pin::Pin;

use laravel::OrAbort;
use laravel::auth::Authenticatable;
use laravel::http::Request;

use crate::HasPermissions;
use crate::commands::AtTheConsole;
use crate::holdings::{self, Key};

/// Who changes roles or what someone holds.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Actor {
    /// Someone at the console, who may grant anything. Only the console commands can say so: no request makes one.
    Operator(AtTheConsole),
    /// A super admin, who holds everything.
    SuperAdmin,
    /// Anyone else, bound by what they hold.
    Holder(Key),
}

impl Actor {
    pub(crate) fn of(holder: &(impl HasPermissions + ?Sized)) -> Self {
        if holder.is_super_admin() {
            Self::SuperAdmin
        } else {
            Self::Holder(holdings::key(holder))
        }
    }
}

type Pending<'a> = Pin<Box<dyn Future<Output = laravel::Result<Actor>> + Send + 'a>>;

/// Who sends a request to the role routes, through the application's user type, which
/// [`PermissionsServiceProvider::new`](crate::PermissionsServiceProvider::new) is given.
#[derive(Clone, Copy)]
pub(crate) struct RequestActor(for<'a> fn(&'a Request) -> Pending<'a>);

impl std::fmt::Debug for RequestActor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RequestActor").finish_non_exhaustive()
    }
}

impl RequestActor {
    pub(crate) fn new<U>() -> Self
    where
        U: Authenticatable + HasPermissions + Send + 'static,
    {
        Self(user_of::<U>)
    }

    /// The user who sends `request`; a guest gets `401`.
    pub(crate) async fn of(self, request: &Request) -> laravel::Result<Actor> {
        (self.0)(request).await
    }
}

fn user_of<U>(request: &Request) -> Pending<'_>
where
    U: Authenticatable + HasPermissions + Send + 'static,
{
    Box::pin(async move {
        let user = request.user::<U>().await?.or_abort(401)?;

        Ok(Actor::of(&user))
    })
}
