# Upgrading

After `cargo update`, run `laravel permissions:ui` with `ui`, so the pages in `resources/js` match the new version;
`assert_ui_current` fails until you do.

From 0.2.2 on, two roles whose names look alike, saved before, both stay, but neither can be saved under its name any
more: saving fails with `NAME_TAKEN`, even to change only what it grants. Rename one of the two, and both save again.

## From 0.13 to 0.14

Upgrade the application to laravel-rust 0.7 first, as its `docs/upgrade.md` describes for 0.6 and 0.7, and raise this
dependency to `0.14` in the same step. With `ui`, raise `laravel-rust-wayfinder` to `0.6` too, run
`laravel permissions:ui`, then `laravel wayfinder:generate`. There is no migration.

The new plurals and singulars of laravel-rust 0.6 change nothing here: the tables stay `roles`, `role_permissions`,
`user_roles` and `user_permissions`, and the routes' parameter stays `{role}`. A holder of yours whose table's name
changes, such as a model `Medium`, keeps it with `#[model(table = "…")]`.

An application that collects the menu entries of several of this author's packages in one list raises them in the same
step: `MenuItem` is one type only where they use the same `laravel-rust-support`, here 0.3.

## From 0.12 to 0.13

Raise the version to `0.13`. With `ui`, run `laravel permissions:ui`, then `laravel wayfinder:generate`, as after every
update. A label is spelled in English with `text!`, which the crate re-exports:

```rust,ignore
// Before
use laravel_rust_permissions::{Permission, PermissionGroup};

pub const VIEW_CONTACTS: Permission = Permission::new("crm.contacts.view", "View contacts");
pub const CRM: PermissionGroup = PermissionGroup::new("CRM", &[VIEW_CONTACTS]);

// After
use laravel_rust_permissions::{Permission, PermissionGroup, text};

pub const VIEW_CONTACTS: Permission = Permission::new("crm.contacts.view", text!("View contacts"));
pub const CRM: PermissionGroup = PermissionGroup::new(text!("CRM"), &[VIEW_CONTACTS]);
```

`permission!("crm.contacts.view")` is gone: its label was the key `permissions.crm.contacts.view`. Write
`Permission::new("crm.contacts.view", text!("View contacts"))` instead, and in your `lang/<locale>.json` move the
translation from that key to the English text. A label that was a key elsewhere doesn't compile until it is the English
text. Where you read a label, `label()` is a `Text` now: `lang::get!(permission.label().english())` says it in the
request's language. Nothing else changes; the names stored with the roles stay the same.

## From 0.11 to 0.12

Raise the version to `0.12`. With `ui`, run `laravel permissions:ui`, then `laravel wayfinder:generate`, as after every
update. `MESSAGES` is gone, and with it the names your translations used: delete those under `validation.permissions_…`,
as German comes with the package. For another language or your own wording, add the English text to your
`lang/<locale>.json`, which wins over the package's. The language is the framework's, `APP_LOCALE` or
`lang::set_locale`, which laravel-rust-localization sets from 0.8.1 on. Nothing else changes.

An application that collects the menu entries of several of this author's packages in one list raises them in the same
step: `MenuItem` is one type only where they use the same `laravel-rust-support`, here 0.2.

## From 0.10 to 0.11

Upgrade the application to laravel-rust 0.5 first, as its `docs/upgrade.md` describes, and raise this dependency to
`0.11` in the same step. With `ui`, raise `laravel-rust-wayfinder` to `0.5` too and run `laravel permissions:ui`, as
after every update. Nothing else changes.

## From 0.9 to 0.10

Raise the version to `0.10`. With `ui`, run `laravel permissions:ui`, as after every update. `HasPermissions` has a new
method, `sync_access`, with a default. A holder type with an inherent method of that name (in its own `impl` block)
keeps compiling, and `holder.sync_access(..)` and `Type::sync_access(..)` still call its own: call the package's as
`HasPermissions::sync_access(&holder, ..)`. A holder type with a method of that name from another trait of yours no
longer compiles where it is called (E0034, multiple applicable items), also as `Type::sync_access(..)`: name the trait,
`<Type as YourTrait>::sync_access(..)` or `YourTrait::sync_access(&holder, ..)`, or rename the method. Nothing else
changes; where you set roles and permissions one after the other, `sync_access` does both and tells one
`AccessChanged` instead of `RolesChanged` and `DirectPermissionsChanged`, so listeners of those two hear nothing from
it.

## From 0.8 to 0.9

Upgrade the application to laravel-rust 0.4 first, as its `docs/upgrade.md` describes, and raise this dependency to
`0.9` in the same step. With `ui`, raise `laravel-rust-wayfinder` to `0.4` too and run `laravel permissions:ui`, as
after every update. Nothing else changes.

## From 0.7 to 0.8

Raise the version to `0.8`. With `ui`, raise `laravel-rust-wayfinder` to 0.3.5 or newer, run `laravel permissions:ui`,
then `laravel wayfinder:generate`. Then:

1. A deletion refused only for permissions of switched-off groups that the person deleting doesn't hold fails on
   `switched_off`, not on `permissions`. Read the error there in a JSON client or a test.
2. An application that calls the handler `roles::edit` itself hands it the request too.

## From 0.6 to 0.7

Raise the version to `0.7`. With `ui`, run `laravel permissions:ui`, then `laravel wayfinder:generate`. Then:

1. A `match` on `roles::RoleSort` needs a `_` arm: the enum is `#[non_exhaustive]` now, so a new way to sort isn't a
   breaking change.
2. `MenuItem` is `laravel_rust_support::MenuItem`, still re-exported here, with the same fields. It can't be built with
   a struct literal any more; use `MenuItem::new(label, href, flag)`.
3. `GET /roles/{role}` sends a browser to the role's form; a client that asks for JSON still gets the role. An
   application that calls the handler `roles::show` itself hands it the request too.

## From 0.6.0 to 0.6.1

Giving and taking count the stored permissions of switched-off groups: someone who gave a role carrying one they don't
hold, or deleted it, is refused now. With `ui`, run `laravel permissions:ui`, then `laravel wayfinder:generate`, as the
role form and `UserAccess` show those permissions.

## From 0.5 to 0.6

The pages' props are typed by the package now, as Rust structs `wayfinder:generate` writes as TypeScript, and the pages
read them from `@/wayfinder/pages`. Without `ui` nothing changes but the version.

1. Raise the version to `0.6`.
2. With `ui`: add `laravel-rust-wayfinder` 0.3.5 or newer and register its `WayfinderServiceProvider`, if the
   application doesn't have it yet.
3. Run `laravel permissions:ui`, then `laravel wayfinder:generate`. The command removes
   `resources/js/vendor/permissions/types.ts`: code of your own that imported `Permission` or `PermissionGroup` from it
   imports them from `@/wayfinder/pages`.

## From 0.4 to 0.5

Upgrade the application to laravel-rust 0.3 first, as its `docs/upgrade.md` describes, and raise this dependency to
`0.5` in the same step. Nothing else changes.

## From 0.3 to 0.4

Raise the version to `0.4`. The role routes bring their guard with them now, and need to know who may use them:

1. Implement `RoleManager` for your user type, with the answer your guard gave until now:

   ```rust
   impl RoleManager for User {
       async fn may_manage_roles(&self) -> laravel::Result<bool> {
           self.has_permission(&MANAGE_ROLES).await
       }
   }
   ```

2. Mount `routes::<User>` and leave your guard out:
   `route.prefix("/admin").group(laravel_rust_permissions::routes::<User>)`.
3. Someone signed in who may not manage roles gets `404` there instead of the `403` of `RequirePermission`.

## From 0.2 to 0.3

`cargo update` stays within 0.2, so raise the version yourself, to `0.3`. The compiler then shows every place to change:

1. The provider takes your user type, `keep_for_self` no longer does:
   `PermissionsServiceProvider::new::<User>(catalog).keep_for_self([MANAGE_ROLES])`. Without permissions to keep, leave
   `keep_for_self` out.
2. `PermissionGroup` is built with `PermissionGroup::new(label, &[..])`; a `Permission`'s and a `PermissionGroup`'s
   fields are read with `name()`, `label()` and `permissions()`.
3. `permissions()` and `direct_permissions()` of `HasPermissions` return a `BTreeSet<Permission>`, `Role::permissions()`
   a `Vec<Permission>`, each sorted by name and only with permissions the catalog declares. Where you need names, as in
   JSON, map them: `.iter().map(Permission::name)`. `Role::permissions()` of a system role is the whole catalog.
4. `RoleInput::permissions` is a `Vec<String>`: `RoleInput { name, permissions: vec![..] }` instead of `Some(vec![..])`.
   A request has to send it: left out or `null`, it fails with `PERMISSIONS_AS_LIST`, where 0.2 took both for none. For
   a change that keeps what it leaves out, as a tool that only renames, take `RoleChanges` with `Role::change_as`.
5. A permission declared twice in the catalog stops the application from starting; give each its own name.
6. The role routes: `PUT` needs `permissions`, `[]` for none; `PATCH` keeps them when it leaves them out; `null` fails
   everywhere. A client that sent `{ "name": … }` to clear a role sends `"permissions": []` now. Run `laravel
   permissions:ui`, so the package's form sends `[]` once every box is unticked: an Inertia form sends JSON, which can
   hold an empty list. A classic form (`application/x-www-form-urlencoded`) can't, so its `PUT` with no box ticked gets
   422 instead of a role without permissions; send such forms as JSON, or with `PATCH` to keep the permissions.
7. Translate `PERMISSIONS_AS_LIST` and `UNKNOWN_ROLE`, in `MESSAGES` as `permissions_permissions_as_list` and
   `permissions_unknown_role`.

What a role grants and what someone holds now skip permissions no module declares any more: they grant nothing, and they
no longer keep someone who doesn't hold them from saving a role that still has one. The next save of such a role drops
them from the database; those of a group the catalog has [switched
off](https://docs.rs/laravel-rust-permissions/latest/laravel_rust_permissions/#2-register-the-provider) stay from 0.5.1
on. So
`has_permission` answers `false` for a permission the catalog doesn't declare, whatever is stored: declare every
permission your code checks.

## From 0.1 to 0.2

`cargo update` stays within 0.1, so raise the version yourself:

1. In `Cargo.toml`: `laravel-rust-permissions = { version = "0.2", … }`.
2. Register a password check: `.confirm_passwords_with(..)` with a `PasswordConfirmation` of your own (see [Register the
   provider](https://docs.rs/laravel-rust-permissions/latest/laravel_rust_permissions/#2-register-the-provider)).
   Without it, changing a role someone holds fails with a server error.
3. Name your other kinds of holders, if you have any: `.other_holders([..])`.
4. Translate `PASSWORD_REQUIRED`: it is in `MESSAGES` as `permissions_password_required`.
5. With `ui`, run `laravel permissions:ui`.

Nothing else changes for code of your own: `RoleInput` and the functions such as `Role::update_as` stay as they were.
Only a route of your own that mounts the package's handlers one by one changes: `roles::update` takes its body as
`ValidRequest<RoleForm>` now, the fields of `RoleInput` and `current_password`, and `roles::destroy` as
`ValidRequest<RoleDeletion>`.
