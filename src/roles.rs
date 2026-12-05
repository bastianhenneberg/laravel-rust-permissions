//! The routes for managing roles: `index`, `show`, `store`, `update` and `destroy`, and with the `ui` feature the
//! forms `create` and `edit`.
//!
//! A client that asks for JSON gets JSON from every route: the list, a role with its permissions, `201` with the new
//! role, the changed role, `204` after deleting, `422` with the errors by field. Without the `ui` feature every client
//! gets JSON.
//!
//! With the `ui` feature, a browser gets the pages, and after a change the page it leads to gets `flash.toast`:
//! `{ "type": "success", "message": … }`, or `"error"` with `permissions.roles.system_locked` when a
//! [system role](crate::Role::is_system) was to be changed or deleted. The message is a key of the package's own
//! wording, `laravel-rust-permissions/i18n`, such as `permissions.roles.saved`, for the application to translate and
//! show.
#![expect(
    clippy::missing_errors_doc,
    reason = "route handlers: their errors become HTTP responses, not something a caller handles"
)]

use std::cmp::Reverse;
use std::collections::HashMap;

use laravel::db::{self, col};
use laravel::hash::Password;
use laravel::http::{Created, NoContent};
#[cfg(feature = "ui")]
use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde::{Deserialize, Serialize};

use crate::kept::KeptForSelf;
use crate::password::Passwords;
use crate::{Catalog, Role, RoleInput};

/// A role in the list: what it is called and how many permissions it grants.
#[derive(Debug, Serialize)]
pub(crate) struct ListedRole {
    pub(crate) id: i64,
    pub(crate) name: String,
    pub(crate) is_system: bool,
    pub(crate) permissions: i64,
}

/// A role with the names of the permissions it grants, every one of the catalog for a system role.
#[derive(Serialize)]
struct RoleDetail {
    #[serde(flatten)]
    role: Role,
    permissions: Vec<String>,
}

impl RoleDetail {
    async fn of(role: Role, catalog: &Catalog) -> laravel::Result<Self> {
        let permissions = if role.is_system {
            catalog.names().map(str::to_owned).collect()
        } else {
            role.permissions().await?
        };

        Ok(Self { role, permissions })
    }
}

/// Every role with how many permissions it grants, sorted as asked.
pub(crate) async fn listed(
    catalog: &Catalog,
    sort: RoleSort,
    direction: RoleDirection,
) -> laravel::Result<Vec<ListedRole>> {
    // A permission no module declares any more grants nothing, so it isn't counted...
    let granted: HashMap<i64, i64> = db::table("role_permissions")
        .select(("role_id", col("id").count()))
        .filter(col("permission").is_in(catalog.names().collect::<Vec<_>>()))
        .group_by(["role_id"])
        .get::<(i64, i64)>()
        .await?
        .into_iter()
        .collect();
    let everything = i64::try_from(catalog.names().count())?;

    let mut roles: Vec<ListedRole> = Role::query()
        .order_by(Role::name)
        .get()
        .await?
        .into_iter()
        .map(|role| ListedRole {
            permissions: if role.is_system {
                everything
            } else {
                granted.get(&role.id).copied().unwrap_or_default()
            },
            id: role.id,
            is_system: role.is_system,
            name: role.name,
        })
        .collect();

    // Already by name; a stable sort keeps that order among roles granting as many.
    match (sort, direction) {
        (RoleSort::Name, RoleDirection::Asc) => {}
        (RoleSort::Name, RoleDirection::Desc) => roles.reverse(),
        (RoleSort::Permissions, RoleDirection::Asc) => roles.sort_by_key(|role| role.permissions),
        (RoleSort::Permissions, RoleDirection::Desc) => roles.sort_by_key(|role| Reverse(role.permissions)),
    }

    Ok(roles)
}

/// What the pages say after a change, by the key of its wording in `toasts.ts`.
#[cfg(feature = "ui")]
#[derive(Clone, Copy, Debug)]
enum Toast {
    Created,
    Saved,
    Deleted,
    SystemLocked,
}

#[cfg(feature = "ui")]
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
enum ToastKind {
    Success,
    Error,
}

/// A toast as the pages get it under `flash.toast`.
#[cfg(feature = "ui")]
#[derive(Debug, Serialize)]
struct Flashed {
    r#type: ToastKind,
    message: &'static str,
}

#[cfg(feature = "ui")]
impl Toast {
    fn flashed(self) -> Flashed {
        let (kind, message) = match self {
            Self::Created => (ToastKind::Success, "permissions.roles.created"),
            Self::Saved => (ToastKind::Success, "permissions.roles.saved"),
            Self::Deleted => (ToastKind::Success, "permissions.roles.deleted"),
            Self::SystemLocked => (ToastKind::Error, "permissions.roles.system_locked"),
        };

        Flashed { r#type: kind, message }
    }
}

/// After a change in the browser: the list, with a toast saying what happened.
#[cfg(feature = "ui")]
fn back_to_list(toast: Toast) -> laravel::Result<Response> {
    inertia::flash("toast", toast.flashed())?;

    Ok(redirect!(index).into_response())
}

/// What the role list sorts by, as `sort` in the URL.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum RoleSort {
    /// By name, as the database collates it.
    #[default]
    Name,
    /// By how many permissions a role grants.
    Permissions,
}

/// Which way the role list runs, as `direction` in the URL.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum RoleDirection {
    /// Smallest first.
    #[default]
    Asc,
    /// Largest first.
    Desc,
}

/// How the role list is sorted. Roles are few, so they come on one page.
#[laravel::query]
#[derive(Debug, Default)]
pub struct RoleOrder {
    /// The column, by default the name.
    pub sort: Option<RoleSort>,
    /// The way, by default ascending.
    pub direction: Option<RoleDirection>,
}

/// `GET /roles`: every role with how many permissions it grants, sorted as asked.
pub async fn index(
    catalog: Inject<Catalog>,
    Query(order): Query<RoleOrder>,
    #[cfg_attr(
        not(feature = "ui"),
        expect(unused_variables, reason = "only the pages ask what the client wants")
    )]
    request: Request,
) -> laravel::Result<Response> {
    let (sort, direction) = (order.sort.unwrap_or_default(), order.direction.unwrap_or_default());
    let roles = listed(&catalog, sort, direction).await?;

    #[cfg(feature = "ui")]
    if !request.wants_json() {
        #[derive(Serialize)]
        struct Row {
            #[serde(flatten)]
            role: ListedRole,
            href: String,
        }

        let mut rows = Vec::with_capacity(roles.len());
        for role in roles {
            rows.push(Row {
                href: route!(edit, role = role.id)?,
                role,
            });
        }

        return Ok(inertia::render(
            "vendor/permissions/roles/Index",
            props! {
                roles => rows,
                query => props! { sort => sort, direction => direction },
                create => route!(create)?,
            },
        )
        .into_response());
    }

    Ok(Json(roles).into_response())
}

/// `GET /roles/{role}`: the role with the names of the permissions it grants.
pub async fn show(catalog: Inject<Catalog>, role: Role) -> laravel::Result<Json<impl Serialize>> {
    Ok(Json(RoleDetail::of(role, &catalog).await?))
}

/// `GET /roles/create`: the form for a new role.
#[cfg(feature = "ui")]
pub async fn create(catalog: Inject<Catalog>) -> laravel::Result<inertia::Page> {
    Ok(inertia::render(
        "vendor/permissions/roles/Form",
        props! {
            role => None::<Role>,
            held => false,
            granted => Vec::<String>::new(),
            groups => catalog.groups(),
            action => route!(store)?,
            back => route!(index)?,
        },
    ))
}

/// `POST /roles`: create the role with the chosen permissions.
pub async fn store(input: ValidRequest<RoleInput>) -> laravel::Result<Response> {
    let (form, request) = input.into_parts();
    let acting = Some(laravel::resolve::<KeptForSelf>().await?.acting(&request).await?);
    let role = Role::create_for(acting, form).await?;

    #[cfg(feature = "ui")]
    if !request.wants_json() {
        return back_to_list(Toast::Created);
    }

    let catalog = laravel::resolve::<Catalog>().await?;
    Ok(Created(RoleDetail::of(role, &catalog).await?).into_response())
}

/// `GET /roles/{role}/edit`: the form for an existing role, locked for a system role.
#[cfg(feature = "ui")]
pub async fn edit(catalog: Inject<Catalog>, role: Role) -> laravel::Result<inertia::Page> {
    let action = route!(update, &role)?;
    let held = !role.is_system && role.is_held().await?;
    let RoleDetail { role, permissions } = RoleDetail::of(role, &catalog).await?;

    Ok(inertia::render(
        "vendor/permissions/roles/Form",
        props! {
            action => action,
            back => route!(index)?,
            role => Some(role),
            held => held,
            granted => permissions,
            groups => catalog.groups(),
        },
    ))
}

/// `PUT /roles/{role}`: rename the role and replace its permissions.
///
/// Undone when it would take a [kept permission](crate::PermissionsServiceProvider::keep_for_self) from the
/// person saving it, refused for a system role. Changing the permissions of a role someone holds needs
/// `current_password` ([`confirm_passwords_with`](crate::PermissionsServiceProvider::confirm_passwords_with)); one
/// that is sent is checked in any case.
pub async fn update(mut role: Role, input: ValidRequest<RoleForm>) -> laravel::Result<Response> {
    let (form, request) = input.into_parts();
    let (form, current_password) = form.into_parts();
    // A JSON client gets the role's validation error from `update_for`.
    #[cfg(feature = "ui")]
    if role.is_system && !request.wants_json() {
        return back_to_list(Toast::SystemLocked);
    }

    let acting = Some(laravel::resolve::<KeptForSelf>().await?.acting(&request).await?);
    let passwords = laravel::resolve::<Passwords>().await?;
    // A password is looked at before the transaction, so a wrong guess the application counts isn't undone with it...
    let password_checked = current_password.is_some() || role.changes_access(&form, &role.permissions().await?).await?;
    if password_checked {
        passwords.confirm(&request, current_password.as_ref()).await?;
    }

    db::transaction(async |_| {
        role.lock_for_change().await?;
        let before = role.permissions().await?;
        // ...and asked again under the lock: someone given the role meanwhile gains what nobody confirmed.
        if !password_checked && role.changes_access(&form, &before).await? {
            passwords.require()?;
        }

        Box::pin(role.update_from(acting, form, before)).await
    })
    .await?;

    #[cfg(feature = "ui")]
    if !request.wants_json() {
        return back_to_list(Toast::Saved);
    }

    let catalog = laravel::resolve::<Catalog>().await?;
    Ok(Json(RoleDetail::of(role, &catalog).await?).into_response())
}

/// What the form for an existing role saves: a [`RoleInput`], with the same rules, and the password of whoever
/// saves it.
#[laravel::input]
#[derive(Debug)]
#[validate(authenticated)]
pub struct RoleForm {
    /// As [`RoleInput::name`].
    #[validate(
        required,
        max_length(255),
        not_regex(r"[\p{Cc}\p{Cf}&&[^\x{200C}\x{200D}]]")
            .message("The :attribute field can't contain control or invisible characters.")
    )]
    pub name: String,
    /// As [`RoleInput::permissions`].
    #[validate(distinct)]
    pub permissions: Option<Vec<String>>,
    /// Needed when the role's holders gain or lose a permission
    /// ([`confirm_passwords_with`](crate::PermissionsServiceProvider::confirm_passwords_with)).
    pub current_password: Option<Password>,
}

impl RoleForm {
    fn into_parts(self) -> (RoleInput, Option<Password>) {
        let Self {
            name,
            permissions,
            current_password,
        } = self;

        (RoleInput { name, permissions }, current_password)
    }
}

/// What deleting a role takes: the password of whoever deletes it, when someone holds the role.
#[laravel::input]
#[derive(Debug)]
#[validate(authenticated)]
pub struct RoleDeletion {
    /// Needed when someone holds the role
    /// ([`confirm_passwords_with`](crate::PermissionsServiceProvider::confirm_passwords_with)).
    pub current_password: Option<Password>,
}

/// `DELETE /roles/{role}`: delete the role; its holders lose what it granted.
///
/// Undone when it would take a [kept permission](crate::PermissionsServiceProvider::keep_for_self) from the
/// person deleting it, refused for a system role. Needs `current_password` when someone holds the role; one that is
/// sent is checked in any case.
pub async fn destroy(role: Role, input: ValidRequest<RoleDeletion>) -> laravel::Result<Response> {
    let (deletion, request) = input.into_parts();
    // A JSON client gets the role's validation error from `delete_for`.
    #[cfg(feature = "ui")]
    if role.is_system && !request.wants_json() {
        return back_to_list(Toast::SystemLocked);
    }

    let acting = Some(laravel::resolve::<KeptForSelf>().await?.acting(&request).await?);
    let passwords = laravel::resolve::<Passwords>().await?;
    // As in `update`: the password before the transaction, whether it's needed once more under the lock.
    let password_checked = deletion.current_password.is_some() || (!role.is_system && role.is_held().await?);
    if password_checked {
        passwords.confirm(&request, deletion.current_password.as_ref()).await?;
    }

    db::transaction(async |_| {
        role.lock_for_change().await?;
        if !password_checked && !role.is_system && role.is_held().await? {
            passwords.require()?;
        }

        Box::pin(role.delete_for(acting)).await
    })
    .await?;

    #[cfg(feature = "ui")]
    if !request.wants_json() {
        return back_to_list(Toast::Deleted);
    }

    Ok(NoContent.into_response())
}

#[cfg(all(test, feature = "ui"))]
mod tests {
    use super::Toast;

    #[test]
    fn every_toast_has_its_wording_in_both_languages() {
        let wording = include_str!("../resources/js/vendor/permissions/toasts.ts");

        for toast in [Toast::Created, Toast::Saved, Toast::Deleted, Toast::SystemLocked] {
            let key = format!("'{}':", toast.flashed().message);
            assert_eq!(wording.matches(&key).count(), 2, "{key} in toasts.ts");
        }
    }
}
