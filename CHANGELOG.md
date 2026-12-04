# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project follows
[Semantic Versioning](https://semver.org/).

## 0.1.0 – Unreleased

First release. The package grew inside an application and moved into a repository of its own.

### Added

- Permissions declared in code, grouped in a `Catalog`; roles in the database, held by users and by other kinds of holder with tables of their own.
- `HasPermissions` to check, give, take and sync roles and permissions, remembered for the rest of the request.
- `RequirePermission` middleware with `new`, `any` and `all`.
- No escalation: `ensure_may_grant`, `may_change` and `held_beyond`, and the same checks on the package's routes.
- Routes for roles that answer JSON, and with the `ui` feature Inertia pages, written into the application with `laravel permissions:ui`, which replaces only files it wrote itself, and checked with `assert_ui_current`. The wording of the toasts is in `vendor/permissions/toasts.ts` of its own, to load with every page. They use the application's shadcn/ui components and its table, handed in with `PermissionsUi`.
- The feature flag `permissions` (`administration`) for the routes; checks keep working while it is off.
- Console commands: `permissions:roles`, `permissions:create-role`, `permissions:delete-role`, `permissions:assign-role`, `permissions:remove-role` and `permissions:show`.
- `menu()`, the package's pages as data for the application's menu.
