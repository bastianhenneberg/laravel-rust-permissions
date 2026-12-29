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
use std::collections::{BTreeSet, HashMap, HashSet};

use laravel::db::{self, col};
use laravel::hash::Password;
use laravel::http::{Created, NoContent};
#[cfg(feature = "ui")]
use laravel::inertia;
use laravel::lang;
use laravel::prelude::*;
use laravel::validation::{Sometimes, ValidRequest, invalid};
use serde::{Deserialize, Serialize};

#[cfg(feature = "ui")]
use crate::PermissionGroup;
use crate::actor::RequestActor;
#[cfg(feature = "ui")]
use crate::grant::not_held_by;
use crate::password::Passwords;
use crate::role::Listed;
use crate::{Catalog, PERMISSIONS_AS_LIST, Permission, Role, RoleChanges, RoleInput};

/// A role in the list: what it is called, how many permissions it grants, and how many of switched-off groups it
/// stores beside them.
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "ui", derive(ts_rs::TS), ts(rename = "PermissionsListedRole"))]
pub(crate) struct ListedRole {
    pub(crate) id: i64,
    pub(crate) name: String,
    pub(crate) is_system: bool,
    pub(crate) permissions: i64,
    /// Those of switched-off groups, which grant nothing now and again once their group is on.
    pub(crate) switched_off: i64,
}

/// A role with the names of the permissions it grants, every one of the catalog for a system role.
#[derive(Serialize)]
struct RoleDetail {
    #[serde(flatten)]
    role: Role,
    permissions: Vec<&'static str>,
}

impl RoleDetail {
    async fn of(role: Role) -> laravel::Result<Self> {
        let permissions = role.permissions().await?.iter().map(Permission::name).collect();

        Ok(Self { role, permissions })
    }
}

/// Every role with how many permissions it grants and how many of switched-off groups it stores, sorted as asked.
pub(crate) async fn listed(
    catalog: &Catalog,
    sort: RoleSort,
    direction: RoleDirection,
) -> laravel::Result<Vec<ListedRole>> {
    let switched_off: HashSet<&str> = catalog.switched_off_names().collect();
    // A permission no module declares any more grants nothing, so it isn't counted.
    let stored: Vec<(i64, String)> = db::table("role_permissions")
        .select(["role_id", "permission"])
        .filter(col("permission").is_in(catalog.names().chain(switched_off.iter().copied()).collect::<Vec<_>>()))
        .get()
        .await?;
    let mut counts: HashMap<i64, (i64, i64)> = HashMap::new();
    for (role_id, permission) in &stored {
        let (granted, off) = counts.entry(*role_id).or_default();
        if switched_off.contains(permission.as_str()) {
            *off += 1;
        } else {
            *granted += 1;
        }
    }
    let everything = (
        i64::try_from(catalog.names().count())?,
        i64::try_from(switched_off.len())?,
    );

    let mut roles: Vec<ListedRole> = Role::query()
        .order_by(Role::name)
        .get()
        .await?
        .into_iter()
        .map(|role| {
            let (permissions, switched_off) = if role.is_system {
                everything
            } else {
                counts.get(&role.id).copied().unwrap_or_default()
            };
            ListedRole {
                id: role.id,
                name: role.name,
                is_system: role.is_system,
                permissions,
                switched_off,
            }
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
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum RoleSort {
    /// By name, as the database collates it.
    #[default]
    Name,
    /// By how many permissions a role grants.
    Permissions,
}

// Not `#[non_exhaustive]`, unlike the crate's other enums: a list runs one of two ways, and a `match` on them may stay
// without a wildcard.
/// Which way the role list runs, as `direction` in the URL.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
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
        let mut rows = Vec::with_capacity(roles.len());
        for role in roles {
            rows.push(RoleRow {
                href: route!(edit, role = role.id)?,
                role,
            });
        }

        let page = IndexPage {
            roles: rows,
            query: RoleQuery { sort, direction },
            create: route!(create)?,
        };
        return Ok(page.render().into_response());
    }

    Ok(Json(roles).into_response())
}

/// `GET /roles/{role}`: the role with the names of the permissions it grants. A browser, which has
/// no use for that as JSON, goes to the role's form.
pub async fn show(
    role: Role,
    #[cfg_attr(
        not(feature = "ui"),
        expect(unused_variables, reason = "only the pages ask what the client wants")
    )]
    request: Request,
) -> laravel::Result<Response> {
    #[cfg(feature = "ui")]
    if !request.wants_json() {
        return Ok(redirect!(edit, role = role.id).into_response());
    }

    Ok(Json(RoleDetail::of(role).await?).into_response())
}

/// `GET /roles/create`: the form for a new role.
#[cfg(feature = "ui")]
pub async fn create(catalog: Inject<Catalog>) -> laravel::Result<inertia::Page> {
    let page = FormPage {
        role: None,
        held: false,
        granted: Vec::new(),
        not_held: Vec::new(),
        switched_off: Vec::new(),
        groups: catalog.groups().to_vec(),
        action: route!(store)?,
        back: route!(index)?,
    };
    Ok(page.render())
}

/// `POST /roles`: create the role with the chosen permissions.
pub async fn store(input: ValidRequest<RoleInput>) -> laravel::Result<Response> {
    let (form, request) = input.into_parts();
    let actor = laravel::resolve::<RequestActor>().await?.of(&request).await?;
    let role = Role::create_for(actor, form).await?;

    #[cfg(feature = "ui")]
    if !request.wants_json() {
        return back_to_list(Toast::Created);
    }

    Ok(Created(RoleDetail::of(role).await?).into_response())
}

/// `GET /roles/{role}/edit`: the form for an existing role, locked for a system role.
#[cfg(feature = "ui")]
pub async fn edit(catalog: Inject<Catalog>, role: Role, request: Request) -> laravel::Result<inertia::Page> {
    let action = route!(update, &role)?;
    let held = !role.is_system && role.is_held().await?;
    let (granted, switched_off) = role.granted_and_switched_off().await?;
    let actor = laravel::resolve::<RequestActor>().await?.of(&request).await?;
    let stored: Vec<Permission> = granted.iter().chain(&switched_off).copied().collect();
    let not_held = not_held_by(actor, &stored).await?;

    let page = FormPage {
        role: Some(role),
        held,
        granted: granted.iter().map(Permission::name).collect(),
        not_held: not_held.iter().map(Permission::name).collect(),
        switched_off,
        groups: catalog.groups().to_vec(),
        action,
        back: route!(index)?,
    };
    Ok(page.render())
}

/// `PUT /roles/{role}`: rename the role and replace its permissions, which it needs, `[]` for none; `PATCH`, the
/// same, but a role whose `permissions` are left out keeps them.
///
/// A form also sends what it showed when it opened, as `name_seen` and `permissions_seen`: then only what differs from
/// that changes, and what someone else changed meanwhile stays.
///
/// Undone when it would take a [kept permission](crate::PermissionsServiceProvider::keep_for_self) from the
/// person saving it, refused for a system role. Changing the permissions of a role someone holds needs
/// `current_password` ([`confirm_passwords_with`](crate::PermissionsServiceProvider::confirm_passwords_with)); one
/// that is sent is checked in any case.
pub async fn update(mut role: Role, input: ValidRequest<RoleForm>) -> laravel::Result<Response> {
    let (form, request) = input.into_parts();
    let (changes, current_password) = form.into_parts();
    let seen: RoleSeen = request.validate().await?;
    if request.method() == laravel::http::Method::PUT && changes.permissions.is_missing() {
        invalid!(permissions => lang::get!(PERMISSIONS_AS_LIST));
    }
    // A JSON client gets the role's validation error from `update_for`.
    #[cfg(feature = "ui")]
    if role.is_system && !request.wants_json() {
        return back_to_list(Toast::SystemLocked);
    }

    let actor = laravel::resolve::<RequestActor>().await?.of(&request).await?;
    let passwords = laravel::resolve::<Passwords>().await?;
    // A password is looked at before the transaction, so a wrong guess the application counts isn't undone with it.
    let now = role.permissions().await?;
    let password_checked =
        current_password.is_some() || role.changes_access(&seen.onto(&role, &changes, &now), &now).await?;
    if password_checked {
        passwords.confirm(&request, current_password.as_ref()).await?;
    }

    db::transaction(async |_| {
        role.lock_for_change().await?;
        let before = role.permissions().await?;
        let input = seen.onto(&role, &changes, &before);
        // ...and asked again under the lock: someone given the role meanwhile gains what nobody confirmed.
        if !password_checked && role.changes_access(&input, &before).await? {
            passwords.require()?;
        }

        Box::pin(role.update_from(actor, input, before)).await
    })
    .await?;

    #[cfg(feature = "ui")]
    if !request.wants_json() {
        return back_to_list(Toast::Saved);
    }

    Ok(Json(RoleDetail::of(role).await?).into_response())
}

/// What the form for an existing role saves: [`RoleChanges`], with the same rules, and the password of whoever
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
    /// As [`RoleChanges::permissions`]; `PUT` needs them.
    #[validate(Listed, distinct)]
    pub permissions: Sometimes<Vec<String>>,
    /// Needed when the role's holders gain or lose a permission
    /// ([`confirm_passwords_with`](crate::PermissionsServiceProvider::confirm_passwords_with)).
    pub current_password: Option<Password>,
}

impl RoleForm {
    fn into_parts(self) -> (RoleChanges, Option<Password>) {
        let Self {
            name,
            permissions,
            current_password,
        } = self;

        (RoleChanges { name, permissions }, current_password)
    }
}

/// What the form showed when it opened, sent beside [`RoleForm`]: what someone else changed since isn't the sender's
/// change. Left out, what is sent counts as it stands.
#[laravel::input]
#[validate(authenticated)]
struct RoleSeen {
    name_seen: Option<String>,
    #[validate(Listed, distinct)]
    permissions_seen: Sometimes<Vec<String>>,
}

impl RoleSeen {
    /// `role`, granting `before` now, with what `changes` changes of what its sender saw.
    fn onto(&self, role: &Role, changes: &RoleChanges, before: &[Permission]) -> RoleInput {
        let mut input = changes.onto(before);
        if self.name_seen.as_ref() == Some(&input.name) {
            input.name.clone_from(&role.name);
        }
        if let (Sometimes::Present(sent), Sometimes::Present(seen)) = (&changes.permissions, &self.permissions_seen) {
            let mut now: BTreeSet<String> = before.iter().map(|permission| permission.name().to_owned()).collect();
            now.retain(|name| sent.contains(name) || !seen.contains(name));
            now.extend(sent.iter().filter(|name| !seen.contains(name)).cloned());
            input.permissions = now.into_iter().collect();
        }

        input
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
pub async fn destroy(mut role: Role, input: ValidRequest<RoleDeletion>) -> laravel::Result<Response> {
    let (deletion, request) = input.into_parts();
    // A JSON client gets the role's validation error from `delete_from`.
    #[cfg(feature = "ui")]
    if role.is_system && !request.wants_json() {
        return back_to_list(Toast::SystemLocked);
    }

    let actor = laravel::resolve::<RequestActor>().await?.of(&request).await?;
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

        Box::pin(role.delete_from(actor)).await
    })
    .await?;

    #[cfg(feature = "ui")]
    if !request.wants_json() {
        return back_to_list(Toast::Deleted);
    }

    Ok(NoContent.into_response())
}

/// The list of roles.
#[cfg(feature = "ui")]
#[derive(laravel_rust_wayfinder::Page)]
#[page("vendor/permissions/roles/Index")]
struct IndexPage {
    /// Every role, sorted as asked.
    roles: Vec<RoleRow>,
    /// How the list is sorted.
    query: RoleQuery,
    /// The form for a new role.
    create: String,
}

/// A role in the list, with the link to its form.
#[cfg(feature = "ui")]
#[derive(Serialize, ts_rs::TS)]
#[ts(rename = "PermissionsRoleRow")]
struct RoleRow {
    #[serde(flatten)]
    role: ListedRole,
    /// The role's form.
    href: String,
}

/// How the list of roles is sorted, with the defaults filled in.
#[cfg(feature = "ui")]
#[derive(Serialize, ts_rs::TS)]
#[ts(rename = "PermissionsRoleQuery")]
struct RoleQuery {
    /// The column.
    sort: RoleSort,
    /// The way.
    direction: RoleDirection,
}

/// The form for a new role, or for one that exists.
#[cfg(feature = "ui")]
#[derive(laravel_rust_wayfinder::Page)]
#[page("vendor/permissions/roles/Form")]
struct FormPage {
    /// The role being edited, none for a new one.
    role: Option<Role>,
    /// Users hold the role: changing its permissions or deleting it needs the password.
    held: bool,
    /// The names of the permissions the role grants.
    granted: Vec<&'static str>,
    /// The names of the permissions the role stores, granted or switched off, that the person looking doesn't hold:
    /// they can't take them away, so neither delete the role.
    not_held: Vec<&'static str>,
    /// The permissions of switched-off groups the role stores: they grant nothing now, and again once their group is
    /// on. Saving keeps them.
    switched_off: Vec<Permission>,
    /// Every permission the application declares, grouped as the form shows them.
    groups: Vec<PermissionGroup>,
    /// Where the form sends the role.
    action: String,
    /// The list of roles.
    back: String,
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
