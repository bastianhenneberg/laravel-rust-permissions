# Requirements

- Rust 1.99 or newer
- `laravel-rust` 0.7 with a database driver
- A `users` table with an `id`, which `user_roles` and `user_permissions` point to. PostgreSQL, MySQL 8.4, MariaDB 11.8
  and SQLite are tested.
- With `ui`: `laravel-rust-wayfinder` 0.6 in the application, with its `WayfinderServiceProvider` registered, for the
  pages' types.

| Feature | Default | What it does |
| --- | --- | --- |
| `ui` | no | The pages for managing roles, rendered with Inertia, and `laravel permissions:ui`. Without it the same routes answer JSON. It brings `typescript` along. |
| `typescript` | no | `ts_rs::TS` for the types pages show, such as `Access`, so a page of yours that passes them on is typed too (see [TypeScript](#typescript)). |

# 1. Install

```sh
cargo add laravel-rust-permissions              # the core and JSON routes
cargo add laravel-rust-permissions --features ui  # with the pages
```

With `ui`, `laravel permissions:ui` writes the pages into `resources/js` once the provider is registered (see
[Migrate](#4-migrate) and [Pages](#pages)).

The pages are built from your application's [shadcn/ui](https://ui.shadcn.com) components `alert`, `badge`, `button`,
`checkbox`, `field` and `input`. While one is missing, the command writes nothing and names the ones to add:

```sh
npx shadcn@latest add alert badge button checkbox field input
```

# 2. Register the provider

Declare your permissions in groups and hand them to the provider:

```rust,no_run
# include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/holder.rs"));
# impl laravel_rust_permissions::RoleManager for User {
#     async fn may_manage_roles(&self) -> laravel::Result<bool> { Ok(true) }
# }
# pub const VIEW_CONTACTS: laravel_rust_permissions::Permission =
#     laravel_rust_permissions::Permission::new("crm.contacts.view", laravel_rust_permissions::text!("View contacts"));
# pub const DELETE_CONTACTS: laravel_rust_permissions::Permission =
#     laravel_rust_permissions::Permission::new(
#         "crm.contacts.delete",
#         laravel_rust_permissions::text!("Delete contacts"),
#     );
# pub const MANAGE_ROLES: laravel_rust_permissions::Permission =
#     laravel_rust_permissions::Permission::new("admin.roles.manage", laravel_rust_permissions::text!("Manage roles"));
# struct CurrentPassword;
# impl laravel_rust_permissions::PasswordConfirmation for CurrentPassword {
#     async fn confirm(&self, _: &laravel::http::Request, _: &laravel::hash::Password) -> laravel::Result<()> { Ok(()) }
# }
# use laravel::Application;
# async fn example() -> laravel::Result<()> {
use laravel_rust_permissions::{Catalog, PermissionGroup, PermissionsServiceProvider, text};

Application::configure()
    .with_providers(|providers| {
        providers.add(
            PermissionsServiceProvider::new::<User>(Catalog::new([
                PermissionGroup::new(text!("CRM"), &[VIEW_CONTACTS, DELETE_CONTACTS]),
                PermissionGroup::new(text!("Administration"), &[MANAGE_ROLES]),
            ]))
            .keep_for_self([MANAGE_ROLES])
            .confirm_passwords_with(CurrentPassword),
        );
    })
# ;
# Ok(())
# }
# fn main() {}
```

`new::<User>` names your user type: the role routes ask it who is changing a role, and refuse to grant or take more than
that person holds; a guest is sent to the login page, or gets 401 as JSON. Without a user type the provider doesn't
compile, so no request is ever taken for the console, which may grant anything. A permission declared twice in the
catalog stops the application from starting.

`keep_for_self` names the permissions nobody can take from themselves, so no one locks themselves out of managing roles;
leave it out to keep none.

A module your application can switch off keeps its permissions declared with `switched_off`:
`Catalog::new([CRM]).switched_off([INVOICES])`. While a group is switched off, its permissions grant nothing and no form
offers them, but saving a role or someone's permissions leaves them stored, so they grant again once the group is back
among the catalog's groups. A permission no group declares, on or off, goes with the next save, so a name declared again
later never grants through an old entry. To switch at runtime, bind the catalog the provider resolves: `app.bind(async
|_app| Ok(Catalog::new(on).switched_off(off)))`. Give the provider itself every group, on and off: its check for a name
declared twice sees only that catalog, not one you bind.

A label is spelled in English with `text!`, which the crate re-exports: it is the key of its translation, which your
application keeps in its `lang/<locale>.json`, and the roles page shows it in the user's language. A key by name, such as
`permissions.crm.contacts.view`, doesn't compile, nor does a plain string.

`confirm_passwords_with` is required as well: changing the permissions of a role someone holds, or deleting it, changes
what they may do, so the role routes ask for the password of whoever does it, in `current_password`, so that a stranger
at an open screen hands out nothing. The check is your application's, with its own limit on wrong guesses:

```rust,no_run
# include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/user.rs"));
use laravel::OrAbort;
use laravel::hash::{self, Password};
use laravel::http::Request;
use laravel::rate_limit::{self, Limit};
use laravel::validation::invalid;
use laravel_rust_permissions::PasswordConfirmation;

struct CurrentPassword;

impl PasswordConfirmation for CurrentPassword {
    async fn confirm(&self, request: &Request, password: &Password) -> laravel::Result<()> {
        let user = request.user::<User>().await?.or_abort(401)?;
        let (key, limit) = (format!("current-password:{}", user.id), Limit::per_minute(5));

        // Counted before the slow check, so that guesses sent at once can't all slip through.
        rate_limit::attempt(&key, limit).await??;
        if !hash::check(password, &user.password).await {
            invalid!(current_password => "The password is incorrect.");
        }

        rate_limit::clear(&key).await
    }
}
# fn main() {}
```

`attempt` counts every try, the right one too, and `clear` forgets them once the password is right; counting only wrong
ones after the check would let guesses sent at once all through while the first is still being checked.

Without `confirm_passwords_with`, those changes fail with a server error. Renaming a role, and changing a role nobody
holds, need no password. The functions such as `Role::update_as` don't ask: whoever calls them decides.

"Someone" means a user, or a holder of another kind you name, such as a service account with [tables of its
own](#3-connect-users): a role only it holds asks for the password too, once you add
`.other_holders([SERVICE_ACCOUNT_TABLES])`. A kind you don't name doesn't count.

# 3. Connect users

Implement `HasPermissions` for your user model:

```rust,no_run
# include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/user.rs"));
use laravel_rust_permissions::HasPermissions;

impl HasPermissions for User {
    fn permission_holder_id(&self) -> i64 {
        self.id
    }
}
# fn main() {}
```

`permission_holder_id` is an `i64`, as the package's tables store it. Where your `id` is a `u64`, as in a new
application, return `self.id.cast_signed()`: a database key fits.

A super admin holds every permission, whatever their roles say. Without one, leave `is_super_admin` out, as above:
nobody is one. With a column for it, return it:

```rust,no_run
# include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/user.rs"));
# impl laravel_rust_permissions::HasPermissions for User {
#     fn permission_holder_id(&self) -> i64 { self.id }
    fn is_super_admin(&self) -> bool {
        self.is_super_admin
    }
# }
# fn main() {}
```

Another kind of holder, such as a service account, brings two tables of its own and returns them from `holder_tables`.
Two changes of a user's roles or permissions at the same moment run one after the other; on MySQL and MariaDB those of
another kind of holder don't, as the package doesn't know its own table: change one such holder from one place at a
time.

# 4. Migrate

With `ui`, write the pages now that the provider is registered, and their props' types:

```sh
laravel permissions:ui
laravel wayfinder:generate
```

The routes' switch (see [Switch it on](#6-switch-it-on)) is a feature flag, kept in the framework's `features` table,
which a new application doesn't have; without it the role routes answer 500. Add a migration for it, unless your
application has one already:

```rust,no_run
// database/migrations/2026_01_01_000000_create_features_table.rs
laravel::feature::table!();
```

Then migrate:

```sh
laravel migrate
```

This creates `features`, and the package's `roles`, `role_permissions`, `user_roles` and `user_permissions`.

# 5. What only your application knows

Your permissions, and who may manage roles: `RoleManager` asks your user type, and the routes can't be mounted without
its answer. They bring their guard with them, `Authenticate` for guests and `404` for everyone `may_manage_roles` turns
away, so mount them under the prefix you choose:

```rust,no_run
# include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/holder.rs"));
# pub const MANAGE_ROLES: laravel_rust_permissions::Permission =
#     laravel_rust_permissions::Permission::new("admin.roles.manage", laravel_rust_permissions::text!("Manage roles"));
# use laravel_rust_permissions::HasPermissions;
use laravel_rust_permissions::RoleManager;

impl RoleManager for User {
    async fn may_manage_roles(&self) -> laravel::Result<bool> {
        self.has_permission(&MANAGE_ROLES).await
    }
}

# fn main() {
# laravel::Application::configure().with_routing(|routing, _| {
routing.web(|route| {
    route.prefix("/admin").group(laravel_rust_permissions::routes::<User>);
});
# });
# }
```

# 6. Switch it on

The routes answer while the feature flag `permissions` is on, which it is by default. Switch it off, and the pages
answer 404 while every permission check keeps working:

```rust,no_run
# async fn example() -> laravel::Result<()> {
laravel::feature::deactivate(laravel_rust_permissions::administration).await?;
# Ok(())
# }
# fn main() {}
```

`laravel feature:purge` without names deletes the stored value of every flag, this one's too. The flag is then back at
its default, so pages that were switched off answer again. To clean up in a deployment, run
`laravel feature:purge --except-defined`, which deletes only the flags the application no longer defines, or keep this
one with `--except permissions`.

`laravel_rust_permissions::menu().await?` lists the package's pages for your menu, with their label key, link and flag,
as `laravel_rust_support::MenuItem`, the type this author's packages list their pages with, and none while the package
is switched off. Show them to whom `may_manage_roles` says yes.

# Pages

With the `ui` feature the pages come with the crate. Run `laravel permissions:ui` after installing and after every
update: it writes them to `resources/js/pages/vendor/permissions` and `resources/js/vendor/permissions`, replacing what
an earlier version wrote, and Vite builds them with your own pages. Check the files in.

The command replaces and removes only files that start with its line `// Generated by laravel-rust-permissions …`. A
file of your own where a page goes, or a symbolic link on the way, stops it before it writes anything, with a message
naming the path; a file of your own in those folders stays where it is.

So that no update goes unnoticed, add a test:

```rust,no_run
#[test]
fn the_pages_of_the_packages_are_current() {
    laravel_rust_permissions::assert_ui_current("resources/js");
}
```

Until the copy matches the crate, it fails with a message that names the files and ends in ``Run `laravel
permissions:ui`.``

The pages read their props from `@/wayfinder/pages`, which `laravel wayfinder:generate` writes from the package's Rust
types, and so does `UserAccess` for the permission groups. Run it after `laravel permissions:ui`.

The pages import shadcn/ui's components from `@/components/ui`, where shadcn puts them in every application, and bring
their own page header and form sections. Their lists are drawn by your application's table, so they look like all of
your lists: render the package's pages inside `PermissionsUi` and hand it your table.

```tsx
import { PermissionsUi } from '@/vendor/permissions/ui';

<PermissionsUi DataTable={DataTable}>{page}</PermissionsUi>
```

`DataTable` takes `PermissionsTableProps` from the same file: columns, rows, a label, the text for no rows, and the
query the server sorts by. The pages also need `react` 19 and `@inertiajs/react` 3.

After a change the package flashes a toast, `flash.toast`, whose `message` is a key of its wording, such as
`permissions.roles.saved`. A toast shows on whichever page the change leads to, so the wording of the toasts alone is in
`@/vendor/permissions/toasts` (`toasts`, by language), small enough to load with every page; the rest of the wording
comes with the pages. Look a toast's key up there when your translations have none.

# Checking permissions

```rust,no_run
# include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/holder.rs"));
# pub const VIEW_CONTACTS: laravel_rust_permissions::Permission =
#     laravel_rust_permissions::Permission::new("crm.contacts.view", laravel_rust_permissions::text!("View contacts"));
# pub const DELETE_CONTACTS: laravel_rust_permissions::Permission =
#     laravel_rust_permissions::Permission::new(
#         "crm.contacts.delete",
#         laravel_rust_permissions::text!("Delete contacts"),
#     );
# use laravel_rust_permissions::HasPermissions;
# async fn example(user: User) -> laravel::Result<()> {
user.has_permission(&VIEW_CONTACTS).await?;
user.has_any_permission(&[VIEW_CONTACTS, DELETE_CONTACTS]).await?;
user.has_all_permissions(&[VIEW_CONTACTS, DELETE_CONTACTS]).await?;
user.permissions().await?;  // everything they hold, sorted by name
# Ok(())
# }
# fn main() {}
```

As middleware: `RequirePermission::<User>::new(..)`, `::any([..])` and `::all([..])`. A guest is asked to sign in like
on any route behind `auth`, someone without the permission gets 403. Built without any permission (`any([])`, `all([])`)
it lets nobody through and answers with a server error.

A permission is also an ability of the framework's, so its own checks take it as they take a policy method:

```rust,no_run
# include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/holder.rs"));
# pub const VIEW_CONTACTS: laravel_rust_permissions::Permission =
#     laravel_rust_permissions::Permission::new("crm.contacts.view", laravel_rust_permissions::text!("View contacts"));
# use laravel::prelude::*;
# async fn example(request: laravel::http::Request, user: User) -> laravel::Result<()> {
request.authorize::<User, _, _>(VIEW_CONTACTS, ()).await?;  // 403 for a guest or without the permission
request.can::<User, _, _>(VIEW_CONTACTS, ()).await?;
user.can(VIEW_CONTACTS, ()).await?;
# Ok(())
# }
# fn main() {}
```

**A token's scopes don't narrow a permission.** Every check here asks what the user may do, not what the token they call
with was given: a token meant only for reading deletes contacts as long as its owner may. On a route that takes tokens,
ask for the scope as well, with the framework's `RequireScopes`:

```rust,no_run
# include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/holder.rs"));
# pub const DELETE_CONTACTS: laravel_rust_permissions::Permission =
#     laravel_rust_permissions::Permission::new(
#         "crm.contacts.delete",
#         laravel_rust_permissions::text!("Delete contacts"),
#     );
# use laravel::auth::{Authenticate, RequireScopes};
# use laravel_rust_permissions::RequirePermission;
# async fn destroy() {}
# fn routes(route: &mut laravel::routing::Router) {
route
    .delete("/contacts/{contact}", destroy)
    .middleware(Authenticate)
    .middleware(RequirePermission::<User>::new(DELETE_CONTACTS))
    .middleware(RequireScopes::all(["contacts:delete"]));
# }
# fn main() {}
```

In a policy, `user.token_can("contacts:delete")` beside the permission does the same. Someone signed in with a session
has every scope, so one route serves both.

Why `RequirePermission` refused is logged at `DEBUG` under the target `laravel_rust_permissions`: the holder's key, the
permissions the route asks for and whether it needs all of them. A log level of `info` or above, as in production,
leaves it out.

# Giving and taking

```rust,no_run
# include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/holder.rs"));
# pub const VIEW_CONTACTS: laravel_rust_permissions::Permission =
#     laravel_rust_permissions::Permission::new("crm.contacts.view", laravel_rust_permissions::text!("View contacts"));
# use laravel_rust_permissions::{HasPermissions, Role};
# async fn example(user: User, sales: Role, support: Role, role: Role) -> laravel::Result<()> {
user.assign_role(&sales).await?;
user.remove_role(&sales).await?;
user.sync_roles(&[sales, support]).await?;
user.give_permission(&VIEW_CONTACTS).await?;
user.revoke_permission(&VIEW_CONTACTS).await?;
role.sync_permissions(&[VIEW_CONTACTS]).await?;
# Ok(())
# }
# fn main() {}
```

These change what they are told to. Where a person decides, check first that they may: `ensure_may_grant` refuses a
permission they don't hold, `may_change` tells whether they may change an account at all, and `held_beyond` what stands
in the way. The package's own routes do this already.

A request remembers what a holder holds, so asking again costs no query. Where you decide under a lock, call
`forget_permissions_of(&user)` once you hold it: a permission taken since the request began then counts.

The permissions of a [switched-off](#2-register-the-provider) group count here too, on both sides: they grant nothing
now, but again once the group is on. So only who holds one, through a role or directly, gives a role that stores it,
deletes such a role or changes someone who holds it. The forms show them ticked and locked under "Switched off".

Check and give in one transaction, the check first. `ensure_may_grant` holds the roles it is given until that
transaction ends, whoever gives them, so nobody changes or deletes one of them between the check and the giving; a role
deleted since you loaded it fails with `UNKNOWN_ROLE` on `roles`, as `sync_roles` does. `ensure_may_grant_to` holds the
holder as well, as its changes do, before it reads what the holder has: a change of the holder at the same moment comes
before the check or after the giving. Outside the transaction, the check reads a state the role or the holder may have
left by the time you give it:

```rust,no_run
# include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/holder.rs"));
# use laravel::db;
# use laravel_rust_permissions::{HasPermissions, Permission, Role, ensure_may_grant_to};
# async fn example(me: User, user: User, roles: Vec<Role>, permissions: Vec<Permission>) -> laravel::Result<()> {
db::transaction(async |_| {
    ensure_may_grant_to(&me, &user, &roles, &permissions).await?;
    user.sync_access(&roles, &permissions).await
})
.await?;
# Ok(())
# }
# fn main() {}
```

`sync_access` sets roles and direct permissions together, as `sync_roles` and `sync_permissions` one after the other
would, and holds the roles, then the holder, in the order `ensure_may_grant_to` does. Where one decision sets both, such
as a form with roles and permissions, it tells one change instead of two (see [Events](#events)), so that what follows
a change of someone's access runs once.

`ensure_may_grant_to` holds the holder also with empty lists, such as for a change that takes everything away, so that
every change of a holder holds it before writing its row; in the opposite order two changes of the same account could
deadlock on PostgreSQL. On MySQL and MariaDB it holds a user by their row, and another kind of holder not at all. For a
change that leaves roles and permissions as they are, such as of a name or an address, don't call it at all: that saves
its query.

# Events

Each change of a role or of what someone holds dispatches an event from `laravel_rust_permissions::events`, inside the
transaction that makes it, and only when something changed: `RoleCreated`, `RoleUpdated` and `RoleDeleted` with the
role's name and permissions before and after, `RolesChanged` and `DirectPermissionsChanged` with the holder's kind (its
`HolderTables`), key, and what it held before and after. `sync_access` dispatches neither of the last two but one
`AccessChanged` with both, the roles and the direct permissions before and after; a list it left as it was is the same
on both sides. They come from the package's pages and console commands and from the methods above alike. Listen with
`#[listener(at_dispatch)]` to act in the same transaction, such as to write an audit log entry that stays or goes with
the change:

```rust,no_run
use laravel::event::{Event, listener};
use laravel_rust_permissions::events::RoleUpdated;

#[listener(at_dispatch)]
pub async fn note_role_change(event: Event<RoleUpdated>) -> laravel::Result<()> {
    tracing::info!(role = event.role_id, from = %event.before.name, to = %event.after.name, "role changed");
    Ok(())
}
# fn main() {}
```

An event doesn't say who made the change: the listener runs in the request, command or job that made it, and reads that
from there.

# The routes

| Method | Path | With `ui` | As JSON |
| --- | --- | --- | --- |
| GET | `/roles` | the list | the roles, with how many permissions each grants |
| GET | `/roles/create` | the form | – |
| POST | `/roles` | back to the list | 201 with the role |
| GET | `/roles/{role}` | – | the role with its permissions |
| GET | `/roles/{role}/edit` | the form | – |
| PUT, PATCH | `/roles/{role}` | back to the list | the role |
| DELETE | `/roles/{role}` | back to the list | 204 |

`POST` and `PUT` take a whole role: `name` and `permissions`, the names of the permissions it grants, `[]` for none.
`PATCH` takes `name` and, when they change, `permissions`: a role whose `permissions` it leaves out keeps them.
`permissions` left out of `POST` or `PUT`, or `null` anywhere, fails with `PERMISSIONS_AS_LIST`. The package's form
sends `[]` when every box is unticked, as a browser sends no unticked checkbox.

A form that was open for a while also sends what it showed, as `name_seen` and `permissions_seen`: then only what its
sender added, took away or renamed changes, and what someone else changed meanwhile stays. The package's form saves with
`PATCH` and both of them, and leaves `permissions` out when no box changed. Without them, what is sent replaces what the
role is.

A client that asks for JSON (`Accept: application/json`) always gets JSON. Errors come as 422 with the messages by
field: `GRANT_EXCEEDS_OWN`, `TAKING_EXCEEDS_OWN`, `KEPT_FOR_SELF`, `NAME_TAKEN`, `SYSTEM_ROLE_LOCKED`, `UNDECLARED`,
`INVISIBLE_CHARACTERS` and `PASSWORD_REQUIRED`, besides your own on `current_password`. A deletion refused only for
permissions of switched-off groups that the person deleting doesn't hold fails on `switched_off`, so the form shows it
at those.

# Translations

The package's messages are English sentences and come with a German translation, which the framework uses while the
current language is German: `APP_LOCALE=de`, or `lang::set_locale("de")` for a request. For another language, or your
own wording, add the English text to your application's `lang/<locale>.json`; your file wins over the package's:

```json
{
    "Another role already has this name.": "Diese Rolle gibt es schon."
}
```

[`lang/de.json`](https://github.com/bastianhenneberg/laravel-rust-permissions/blob/main/lang/de.json) lists every text
there is to translate.

# Console

| Command | What it does |
| --- | --- |
| `laravel permissions:roles` | Lists the roles. |
| `laravel permissions:create-role <name> [permissions…]` | Creates a role. |
| `laravel permissions:delete-role <name>` | Deletes a role. |
| `laravel permissions:assign-role <user> <role>` | Gives a user a role. |
| `laravel permissions:remove-role <user> <role>` | Takes a role from a user. |
| `laravel permissions:show <user>` | Shows a user's roles and permissions. |
| `laravel permissions:ui` | Writes the pages into `resources/js` (with `ui`). |

The console acts as the operator, who may grant anything, so you can set up the first administrator.

# Without Inertia

Leave the `ui` feature off: the same routes answer JSON for a client of your own (see [The routes](#the-routes)), and
the core's Rust functions serve pages of your own. Two handlers with plain HTML views,
`resources/views/roles/index.html`:

```rust,no_run
# include!(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/doctests/holder.rs"));
use laravel::auth::Auth;
use laravel::prelude::*;
use laravel::view::{View, data, view};
use laravel_rust_permissions::{Role, RoleInput};

pub async fn index() -> laravel::Result<View> {
    let roles = Role::query().order_by(Role::name.asc()).get().await?;

    Ok(view("roles.index", data! { roles }))
}

pub async fn store(auth: Auth<User>, Valid(input): Valid<RoleInput>) -> laravel::Result<Redirect> {
    let me = auth.user().await?.or_abort(401)?;
    // As whoever is signed in: a permission they don't hold is an error on the field.
    Role::create_as(&me, input).await?;

    Ok(Redirect::to("/team/roles"))
}
# fn main() {}
```

`update_as` and `delete_as` change and delete a role the same way, and `user.sync_roles(..)` gives roles after
`may_change` said the person may and `ensure_may_grant_to` checked what they give, in one transaction as above. Before
changing the permissions of a role someone holds, or deleting it, check the password as the package's routes do, and ask
whether anyone holds the role in the transaction that changes it, after locking its row
(`db::table("roles").filter(col("id").eq(role.id)).lock_for_update()`), so someone given the role meanwhile is counted.
When that lock finds no row, the role was deleted meanwhile: stop there, as the routes do with `404`.
`Role::change_as_checking` and `Role::delete_as_checking` do this for you: they take a check of your own, such as
whether people hold the role, and run it first under the lock of the role's row they take anyway, so what it read stays
true until the change is done, without a second lock. The routes read it from their own bodies, `roles::RoleForm` for
`PUT` and `roles::RoleDeletion` for `DELETE`; `RoleInput` stays the role alone.

# TypeScript

With the `typescript` feature, the types a page shows implement [ts-rs](https://crates.io/crates/ts-rs)'s `TS`:
`Access`, `PermissionGroup`, `Permission`, `Role`, `roles::RoleSort` and `roles::RoleDirection`. A page struct of
[laravel-rust-wayfinder](https://crates.io/crates/laravel-rust-wayfinder) can then hold them, and `wayfinder:generate`
writes their TypeScript next to the page's:

```rust,no_run
# #[cfg(feature = "ui")]
# mod example {
use laravel_rust_permissions::Access;
use laravel_rust_wayfinder::Page;

#[derive(Page)]
#[page("users/Form")]
struct Form {
    access: Access,
    action: String,
}
# }
# fn main() {}
```

In TypeScript, `Access` is called `UserAccess` and the role it offers `AccessRole`, so they don't clash with types of
the same name elsewhere, such as the access of an MCP token; the others keep their Rust names:

| Rust | TypeScript |
| --- | --- |
| `Access` | `UserAccess` |
| the role `Access` offers | `AccessRole` |
| `Permission`, `PermissionGroup`, `Role` | `Permission`, `PermissionGroup`, `Role` |
| `roles::RoleSort`, `roles::RoleDirection` | `RoleSort`, `RoleDirection` |

With `ui`, the list of roles adds `PermissionsRoleRow` and `PermissionsRoleQuery`, and `wayfinder:generate` types the
pages `vendor/permissions/roles/Index` and `vendor/permissions/roles/Form`.

Timestamps are `string`, as serde sends them.

ts-rs is part of the public API with this feature on: a new major version of ts-rs comes with a new minor version of
this crate. Without the feature nothing of it is built.

# Limitations

- **One guard.** Roles belong to the application, not to a guard or a team.
- **No wildcards.** `crm.*` is a name like any other, not a pattern.
- **Look-alike names, saved at the same moment, outside PostgreSQL.** A role's name may not look like another's (the
  skeletons of [Unicode Technical Standard #39](https://www.unicode.org/reports/tr39/#Confusable_Detection), with spaces
  as a page shows them): "Аdmin" with a Cyrillic "А" is taken when "Admin" exists. The standard also takes "Kem" for
  "Kern" ("rn" looks like "m"), so such a pair needs another name. On PostgreSQL creating and renaming wait for each
  other under an advisory lock, so two roles saved at the same moment can't get round it; that is tested. On SQLite the
  database writes one transaction at a time, and the second save may fail with a database error instead of `NAME_TAKEN`.
  On MySQL and MariaDB the package takes no lock, so two roles saved at the same moment can both get through.
- **The switch holds `true` or `false`.** The framework counts any other value stored for `permissions` in the
  `features` table as on, and replaces one that isn't JSON with the default, on. Change the switch only through the
  package or `laravel::feature`, never by hand in the table.

