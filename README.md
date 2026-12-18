# Laravel Rust Permissions

Roles and permissions for [Laravel for Rust](https://github.com/laravel/rust-framework) applications: permissions in
your code, roles in the database, and nobody hands out more than they hold.

This is a community package. It is not made, maintained or endorsed by Laravel.

[![crates.io](https://img.shields.io/crates/v/laravel-rust-permissions.svg)](https://crates.io/crates/laravel-rust-permissions)
[![docs.rs](https://img.shields.io/docsrs/laravel-rust-permissions)](https://docs.rs/laravel-rust-permissions)
[![CI](https://github.com/bastianhenneberg/laravel-rust-permissions/actions/workflows/ci.yml/badge.svg)](https://github.com/bastianhenneberg/laravel-rust-permissions/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/crates/l/laravel-rust-permissions.svg)](LICENSE)

[Deutsch](README.de.md)

- **Permissions in code.** A `Permission` is a `const` next to the code it guards, so a typo doesn't compile.
- **Roles in the database**, held by users and other kinds of holders, such as service accounts. A super admin holds
  everything.
- **No escalation.** Granting a permission you don't hold, or taking away one you don't hold, is refused with an error
  on the field.
- **Names nobody mistakes.** A role can't take a name that looks like another's, such as "Аdmin" with a Cyrillic "А".
- **Middleware and the framework's abilities**, so `RequirePermission` and `request.authorize` both take a permission.
- **One query** for a holder's permissions, remembered for the rest of the request.
- **Events** for an audit log, and console commands to set up the first administrator.
- **Pages** for Inertia and React with the `ui` feature; without it, the same routes answer JSON.

## Quick start

```sh
cargo add laravel-rust-permissions --features ui
```

```rust
use laravel_rust_permissions::{HasPermissions, Permission, RequirePermission};

pub const VIEW_CONTACTS: Permission = Permission::new("crm.contacts.view", "View contacts");

route.get("/contacts", contacts::index).middleware(RequirePermission::<User>::new(VIEW_CONTACTS));

if user.has_permission(&VIEW_CONTACTS).await? {
    // ...
}
```

Hand your permissions to the provider, in groups:

```rust
use laravel_rust_permissions::{Catalog, PermissionGroup, PermissionsServiceProvider};

Application::configure()
    .with_providers(|providers| {
        providers.add(
            PermissionsServiceProvider::new::<User>(Catalog::new([
                PermissionGroup::new("CRM", &[VIEW_CONTACTS, DELETE_CONTACTS]),
                PermissionGroup::new("Administration", &[MANAGE_ROLES]),
            ]))
            .keep_for_self([MANAGE_ROLES])
            .confirm_passwords_with(CurrentPassword),
        );
    })
```

```sh
laravel permissions:ui   # writes the pages into resources/js
laravel migrate
```

`User` implements `HasPermissions`, and `CurrentPassword` is your own check of the password before a role someone holds
changes. The [guide on docs.rs](https://docs.rs/laravel-rust-permissions) sets everything up step by step: the user,
the routes, the pages, giving roles in your own handlers, the JSON routes and the console.

## Why this and not spatie-laravel-permission

[`spatie-laravel-permission`](https://crates.io/crates/spatie-laravel-permission) ports Spatie's PHP package to Rust,
with its tables, guards and teams. Take it if you share a database with a PHP application or need teams or several
guards; this package has neither.

This package goes another way:

- Permissions are constants the compiler checks, not names in a table.
- Whoever gives roles or permissions can't give more than they hold, on the pages, as JSON and through
  `ensure_may_grant` in your own code.
- It comes with pages for roles, events for an audit log, and look-alike names refused.

## Status

Early and moving with Laravel for Rust (0.x). A minor version can break your code; every break is listed in the
[CHANGELOG](CHANGELOG.md) with the steps to upgrade. Security fixes go to the latest minor version: report a
vulnerability privately as described in [SECURITY.md](SECURITY.md).

## License

MIT, see [LICENSE](LICENSE).
