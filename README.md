# Laravel Rust Permissions

Roles and permissions for [Laravel for Rust](https://github.com/laravel/rust-framework) applications: permissions in
your code, roles in the database, and the package's pages and routes refuse to hand out more than the granting user
holds.

This is a community package. It is not made, maintained or endorsed by Laravel.

[![crates.io](https://img.shields.io/crates/v/laravel-rust-permissions.svg)](https://crates.io/crates/laravel-rust-permissions)
[![docs.rs](https://img.shields.io/docsrs/laravel-rust-permissions)](https://docs.rs/laravel-rust-permissions)
[![CI](https://github.com/bastianhenneberg/laravel-rust-permissions/actions/workflows/ci.yml/badge.svg)](https://github.com/bastianhenneberg/laravel-rust-permissions/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/crates/l/laravel-rust-permissions.svg)](LICENSE)

[Deutsch](README.de.md)

![A role's form: its permissions in groups, and the password asked for because people hold the role](https://raw.githubusercontent.com/bastianhenneberg/laravel-rust-permissions/main/docs/images/role-form.png)

- **Permissions in code.** A `Permission` is a `const` next to the code it guards, so a mistyped name of the constant
  doesn't compile. The string inside it is yours to get right, once.
- **Roles in the database**, held by users and other kinds of holders, such as service accounts. A super admin holds
  everything.
- **No escalation through its pages and routes.** Granting a permission you don't hold, or taking away one you don't
  hold, is refused with an error on the field; your own code checks the same with `ensure_may_grant`.
- **Names nobody mistakes.** A role can't take a name that looks like another's, such as "Аdmin" with a Cyrillic "А".
- **Middleware and the framework's abilities**, so `RequirePermission` and `request.authorize` both take a permission.
- **One query** for a holder's permissions, remembered for the rest of the request.
- **Events** for an audit log, and console commands to set up the first administrator.
- **Pages** for Inertia and React with the `ui` feature; without it, the same routes answer JSON.

## Quick start

Laravel for Rust 0.5 · Rust 1.99. You need a database driver, the framework's `features` table
(`laravel::feature::table!()`), which a new application doesn't have, a user model that implements `HasPermissions`,
and `CurrentPassword`, your own check of the password before a role someone holds changes. For the pages (`ui`) you
need Inertia with React, `laravel-rust-wayfinder` 0.5 with its provider, the shadcn/ui components
`laravel permissions:ui` names, and a `DataTable` component of your own, handed to the pages with
`<PermissionsUi DataTable={…}>`.

```sh
cargo add laravel-rust-permissions --features ui
```

```rust
use laravel_rust_permissions::{HasPermissions, Permission, RequirePermission, text};

pub const VIEW_CONTACTS: Permission = Permission::new("crm.contacts.view", text!("View contacts"));

route.get("/contacts", contacts::index).middleware(RequirePermission::<User>::new(VIEW_CONTACTS));

if user.has_permission(&VIEW_CONTACTS).await? {
    // ...
}
```

Hand your permissions to the provider, in groups:

```rust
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
```

```sh
laravel permissions:ui       # writes the pages into resources/js
laravel wayfinder:generate   # writes the pages' prop types
laravel migrate
```

The [guide on docs.rs](https://docs.rs/laravel-rust-permissions) sets everything up step by step: the user, the routes,
the pages, giving roles in your own handlers, the JSON routes and the console.

## Why this and not spatie-laravel-permission

[`spatie-laravel-permission`](https://crates.io/crates/spatie-laravel-permission) ports Spatie's PHP package to Rust,
with its tables, guards and teams. Take it if you share a database with a PHP application or need teams or several
guards; this package has neither.

This package goes another way:

- Permissions are constants the compiler checks, not names in a table.
- Whoever gives roles or permissions can't give more than they hold, on the pages, as JSON and through
  `ensure_may_grant` in your own code. There, check with `ensure_may_grant_to` and give with `sync_access` in
  one transaction, the check first, as the
  [guide shows](https://docs.rs/laravel-rust-permissions/latest/laravel_rust_permissions/#giving-and-taking).
- It comes with pages for roles, events for an audit log, and look-alike names refused.

## Status

Early and moving with Laravel for Rust (0.x). A minor version can break your code; every break is listed in the
[CHANGELOG](CHANGELOG.md) with the steps to upgrade. Security fixes go to the latest minor version: report a
vulnerability privately as described in [SECURITY.md](SECURITY.md).

## License

MIT, see [LICENSE](LICENSE).
