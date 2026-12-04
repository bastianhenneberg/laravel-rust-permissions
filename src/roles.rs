//! The pages for managing roles: `index`, `create`, `store`, `edit`, `update` and `destroy`.
//!
//! After a change, the page it leads to gets `flash.toast`: `{ "type": "success", "message": … }`,
//! or `"error"` with `permissions.roles.system_locked` when a [system role](crate::Role::is_system)
//! was to be changed or deleted. The message is a key of the package's own wording,
//! `laravel-rust-permissions/i18n`, such as `permissions.roles.saved`, for the application to
//! translate and show.
#![expect(
    clippy::missing_errors_doc,
    reason = "route handlers: their errors become HTTP responses, not something a caller handles"
)]

use std::cmp::Reverse;
use std::collections::HashMap;

use laravel::container::Inject;
use laravel::db::{self, col};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde::{Deserialize, Serialize};

use crate::kept::KeptForSelf;
use crate::{Catalog, Role, RoleInput};

#[derive(Serialize)]
struct Toast {
    r#type: &'static str,
    message: &'static str,
}

fn confirm(message: &'static str) -> laravel::Result<()> {
    inertia::flash(
        "toast",
        Toast {
            r#type: "success",
            message,
        },
    )
}

fn refuse_system_role() -> laravel::Result<Redirect> {
    inertia::flash(
        "toast",
        Toast {
            r#type: "error",
            message: "permissions.roles.system_locked",
        },
    )?;

    Ok(redirect!(index))
}

#[derive(Serialize)]
struct Listed {
    name: String,
    is_system: bool,
    permissions: i64,
    href: String,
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
pub async fn index(catalog: Inject<Catalog>, Query(order): Query<RoleOrder>) -> laravel::Result<Page> {
    let granted: HashMap<i64, i64> = db::table("role_permissions")
        .select(("role_id", col("id").count()))
        .group_by(["role_id"])
        .get::<(i64, i64)>()
        .await?
        .into_iter()
        .collect();
    let everything = i64::try_from(catalog.names().count())?;

    let mut roles = Vec::new();

    for role in Role::query().order_by(Role::name).get().await? {
        roles.push(Listed {
            permissions: if role.is_system {
                everything
            } else {
                granted.get(&role.id).copied().unwrap_or_default()
            },
            is_system: role.is_system,
            href: route!(edit, &role)?,
            name: role.name,
        });
    }

    let (sort, direction) = (order.sort.unwrap_or_default(), order.direction.unwrap_or_default());
    // Already by name; a stable sort keeps that order among roles granting as many...
    match (sort, direction) {
        (RoleSort::Name, RoleDirection::Asc) => {}
        (RoleSort::Name, RoleDirection::Desc) => roles.reverse(),
        (RoleSort::Permissions, RoleDirection::Asc) => roles.sort_by_key(|role| role.permissions),
        (RoleSort::Permissions, RoleDirection::Desc) => roles.sort_by_key(|role| Reverse(role.permissions)),
    }

    Ok(inertia::render(
        "permissions/roles/Index",
        props! {
            roles,
            query => props! { sort => sort, direction => direction },
            create => route!(create)?,
        },
    ))
}

/// `GET /roles/create`: the form for a new role.
pub async fn create(catalog: Inject<Catalog>) -> laravel::Result<Page> {
    Ok(inertia::render(
        "permissions/roles/Form",
        props! {
            role => None::<Role>,
            granted => Vec::<String>::new(),
            groups => catalog.groups(),
            action => route!(store)?,
            back => route!(index)?,
        },
    ))
}

/// `POST /roles`: create the role with the chosen permissions.
pub async fn store(input: ValidRequest<RoleInput>) -> laravel::Result<Redirect> {
    let (form, request) = input.into_parts();
    let acting = laravel::resolve::<KeptForSelf>().await?.acting(&request).await?;
    Role::create_for(acting, form).await?;
    confirm("permissions.roles.created")?;

    Ok(redirect!(index))
}

/// `GET /roles/{role}/edit`: the form for an existing role, locked for a system role.
pub async fn edit(catalog: Inject<Catalog>, role: Role) -> laravel::Result<Page> {
    let granted = if role.is_system {
        catalog.names().map(str::to_owned).collect()
    } else {
        role.permissions().await?
    };

    Ok(inertia::render(
        "permissions/roles/Form",
        props! {
            action => route!(update, &role)?,
            back => route!(index)?,
            role => Some(role),
            granted => granted,
            groups => catalog.groups(),
        },
    ))
}

/// `PUT /roles/{role}`: rename the role and replace its permissions. Undone when it would take a
/// [kept permission](crate::PermissionsServiceProvider::keep_for_self) from the person saving it,
/// refused for a system role.
pub async fn update(mut role: Role, input: ValidRequest<RoleInput>) -> laravel::Result<Redirect> {
    if role.is_system {
        return refuse_system_role();
    }

    let (form, request) = input.into_parts();
    let acting = laravel::resolve::<KeptForSelf>().await?.acting(&request).await?;
    role.update_for(acting, form).await?;
    confirm("permissions.roles.saved")?;

    Ok(redirect!(index))
}

/// `DELETE /roles/{role}`: delete the role; its holders lose what it granted. Undone when it would
/// take a [kept permission](crate::PermissionsServiceProvider::keep_for_self) from the person
/// deleting it, refused for a system role.
pub async fn destroy(role: Role, request: Request) -> laravel::Result<Redirect> {
    if role.is_system {
        return refuse_system_role();
    }

    let acting = laravel::resolve::<KeptForSelf>().await?.acting(&request).await?;
    role.delete_for(acting).await?;
    confirm("permissions.roles.deleted")?;

    Ok(redirect!(index))
}
