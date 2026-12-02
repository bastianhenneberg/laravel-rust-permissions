//! The pages for managing roles: `index`, `create`, `store`, `edit`, `update` and `destroy`.
#![expect(
    clippy::missing_errors_doc,
    reason = "route handlers: their errors become HTTP responses, not something a caller handles"
)]

use std::collections::HashMap;

use laravel::container::Inject;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;

use crate::role::RolePermission;
use crate::{Catalog, Permission, Role};

/// A new role's name and permissions, as the form submits them.
#[laravel::input]
#[validate(authenticated)]
pub struct NewRole {
    #[validate(required, max_length(255), unique(Role::name))]
    name: String,
    #[validate(distinct)]
    permissions: Option<Vec<String>>,
}

/// An existing role's name and permissions, as the form submits them.
#[laravel::input]
#[validate(authenticated)]
pub struct ChangedRole {
    #[validate(required, max_length(255), unique(Role::name, ignore = route("role")))]
    name: String,
    #[validate(distinct)]
    permissions: Option<Vec<String>>,
}

/// The error when the form names a permission the application doesn't declare. Translate it by this text.
pub const UNDECLARED: &str = "The selected permission does not exist.";

#[derive(Serialize)]
struct Listed {
    name: String,
    permissions: usize,
    href: String,
}

/// `GET /roles`: every role with how many permissions it grants.
pub async fn index() -> laravel::Result<Page> {
    let mut granted: HashMap<i64, usize> = HashMap::new();

    for role_id in RolePermission::query().pluck(RolePermission::role_id).await? {
        *granted.entry(role_id).or_default() += 1;
    }

    let mut roles = Vec::new();

    for role in Role::query().order_by(Role::name).get().await? {
        roles.push(Listed {
            permissions: granted.get(&role.id).copied().unwrap_or_default(),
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
    let permissions = declared(&catalog, &form.permissions.unwrap_or_default())?;
    let role = create!(Role { name: form.name }).await?;

    role.sync_permissions(&permissions).await?;

    Ok(redirect!(index))
}

/// `GET /roles/{role}/edit`: the form for an existing role.
pub async fn edit(catalog: Inject<Catalog>, role: Role) -> laravel::Result<Page> {
    let granted = role.permissions().await?;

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

/// `PUT /roles/{role}`: rename the role and replace its permissions.
pub async fn update(
    catalog: Inject<Catalog>,
    mut role: Role,
    Valid(form): Valid<ChangedRole>,
) -> laravel::Result<Redirect> {
    let permissions = declared(&catalog, &form.permissions.unwrap_or_default())?;

    update!(role { name: form.name }).await?;
    role.sync_permissions(&permissions).await?;

    Ok(redirect!(index))
}

/// `DELETE /roles/{role}`: delete the role; its holders lose what it granted.
pub async fn destroy(role: Role) -> laravel::Result<Redirect> {
    role.delete().await?;
    crate::holdings::forget_everyone().await;

    Ok(redirect!(index))
}

// A permission that is no longer declared in code can't be granted from the form...
fn declared(catalog: &Catalog, names: &[String]) -> laravel::Result<Vec<Permission>> {
    let mut permissions = Vec::with_capacity(names.len());

    for name in names {
        let Some(permission) = catalog.find(name) else {
            invalid!(permissions => UNDECLARED);
        };

        permissions.push(permission);
    }

    Ok(permissions)
}
