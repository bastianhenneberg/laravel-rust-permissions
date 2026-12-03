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

use std::collections::HashMap;

use laravel::container::Inject;
use laravel::db::{self, col};
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde::Serialize;

use crate::kept::KeptForSelf;
use crate::{Catalog, Role};

/// A new role's name and permissions, as the form submits them.
#[laravel::input]
#[derive(Debug)]
#[validate(authenticated)]
pub struct NewRole {
    #[validate(required, max_length(255), unique(Role::name))]
    name: String,
    #[validate(distinct)]
    permissions: Option<Vec<String>>,
}

/// An existing role's name and permissions, as the form submits them.
#[laravel::input]
#[derive(Debug)]
#[validate(authenticated)]
pub struct ChangedRole {
    #[validate(required, max_length(255), unique(Role::name, ignore = route("role")))]
    name: String,
    #[validate(distinct)]
    permissions: Option<Vec<String>>,
}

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

/// `GET /roles`: every role with how many permissions it grants.
pub async fn index(catalog: Inject<Catalog>) -> laravel::Result<Page> {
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

    Ok(inertia::render(
        "permissions/roles/Index",
        props! { roles, create => route!(create)? },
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
pub async fn store(catalog: Inject<Catalog>, Valid(form): Valid<NewRole>) -> laravel::Result<Redirect> {
    let permissions = catalog.permissions(&form.permissions.unwrap_or_default())?;
    let role = create!(Role { name: form.name }).await?;

    role.sync_permissions(&permissions).await?;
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
pub async fn update(
    catalog: Inject<Catalog>,
    mut role: Role,
    input: ValidRequest<ChangedRole>,
) -> laravel::Result<Redirect> {
    if role.is_system {
        return refuse_system_role();
    }

    let (form, request) = input.into_parts();
    let kept = laravel::resolve::<KeptForSelf>().await?;
    let permissions = catalog.permissions(&form.permissions.unwrap_or_default())?;

    db::transaction(async |_| {
        let held = kept.held(&request).await?;

        update!(role { name: form.name }).await?;
        role.sync_permissions(&permissions).await?;

        kept.ensure_still_held(&request, &held).await
    })
    .await?;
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

    let kept = laravel::resolve::<KeptForSelf>().await?;

    db::transaction(async |_| {
        let held = kept.held(&request).await?;

        role.delete().await?;
        crate::holdings::forget_everyone().await;

        kept.ensure_still_held(&request, &held).await
    })
    .await?;
    confirm("permissions.roles.deleted")?;

    Ok(redirect!(index))
}
