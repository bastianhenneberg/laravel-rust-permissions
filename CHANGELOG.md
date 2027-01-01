# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project follows
[Semantic Versioning](https://semver.org/).

## 0.14.3 – 2027-01-02

### Upgrading

Raise the version and run `laravel permissions:ui`; nothing in your code changes, and there is no migration.

### Fixed

- A long name of a role without spaces breaks. Before, it pushed the title of the role's form, the roles of an account
  and, in the list of roles, the number of permissions past the edge of a phone's screen.

## 0.14.2 – 2026-12-29

### Upgrading

Raise the version and run `laravel permissions:ui`; nothing in your code changes, and there is no migration. A form of
your own for roles gains the same by sending `name_seen` and `permissions_seen`, what it showed when it was opened;
without them a role is saved as before.

### Fixed

- Two people who change a role at the same time no longer undo each other's changes. The form sends what its sender
  changed, and what it showed when it was opened: a permission somebody else gave or took meanwhile stays given or
  taken. Before, the form that was saved last put every permission back to what it had shown.

## 0.14.1 – 2026-12-28

### Documentation

- The guide says that permission checks don't take a token's scopes into account, and how to ask for both with the
  framework's `RequireScopes`.
- The guide says what `laravel feature:purge` does to the switch of the routes: without names it switches them on again.

## 0.14.0 – 2026-12-27

The package runs on laravel-rust 0.7.

### Upgrading

See [UPGRADING.md](UPGRADING.md): upgrade the application to laravel-rust 0.7 in the same step. Nothing in your code
changes for this package, there is no migration, and no table or route parameter gets another name.

### Changed

- **Breaking:** the package needs `laravel-rust` 0.7, with `ui` `laravel-rust-wayfinder` 0.6, and its `MenuItem` and
  `Text` are those of `laravel-rust-support` 0.3.

### Added

- `forget_permissions_of` forgets what the request remembers of a holder's permissions, for a decision made under a
  lock: a permission taken since the request began then counts.

## 0.13.1 – 2026-12-26

### Fixed

- A permission given directly stays when one of the holder's roles grants it too. `UserAccess`, the form for a user's
  roles and permissions, locked the box of such a permission and left it out of what it sends, so saving took the direct
  one, and once the role was taken away or deleted, the permission was gone altogether. The box now says only what the
  account has itself and always stays usable; the roles that grant the permission stand beside it by name. The Rust
  side, which always kept the two apart, is unchanged. Run `laravel permissions:ui` to update the form.

  A direct permission lost this way before isn't restored, as nothing in the package's tables says that it was there:
  give it again where an account is meant to keep it without the role.

### Changed

- The text `permissions.users.through_role` gets the names of the roles as `:roles`. A wording of your own without it
  still works and names none.

## 0.13.0 – 2026-12-25

The label of a permission and of a group is a `Text`, which only `text!("…")` makes: a key by name such as
`permissions.crm.contacts.view` doesn't compile, nor does a plain string.

### Upgrading

See [UPGRADING.md](UPGRADING.md): wrap each label in `text!`, and replace `permission!`.

### Changed

- `Permission::new(name, label)` and `PermissionGroup::new(label, permissions)` take the label as a `Text`, and
  `label()` returns it: `Permission::new("crm.contacts.view", text!("View contacts"))`. Both stay `const`. The crate
  re-exports `Text` and `text!` from `laravel-rust-support` 0.2.1. The pages get the label as the same string as
  before.

### Removed

- `permission!`, whose label was a key by name, `permissions.` and the permission's name.

## 0.12.0 – 2026-12-24

The package's messages come with their German translation.

### Upgrading

See [UPGRADING.md](UPGRADING.md): `MESSAGES` is gone.

### Added

- The German translation of every message, `lang/de.json`, looked up by the framework.

### Changed

- `MenuItem` is from `laravel-rust-support` 0.2, as in this author's other packages from now on.

### Fixed

- The pages find an application's own wording, and the labels of its permissions that are keys of a translation, with
  `laravel-rust-localization` 0.9 too, which shares every text by its whole key instead of by groups. Earlier versions
  work as before.

### Removed

- `MESSAGES`, the names to translate the messages under.

## 0.11.0 – 2026-12-23

The package runs on `laravel-rust` 0.5, with `laravel-rust-wayfinder` 0.5 for its pages. Nothing else changes: roles,
permissions, the gate and the pages stay the same.

### Upgrading

This release requires laravel-rust 0.5. Upgrade the application to laravel-rust 0.5 first, as its `docs/upgrade.md`
describes, and raise this dependency to `0.11` in the same step: an application on laravel-rust 0.5 can't use a
package built for 0.4. With `ui`, raise `laravel-rust-wayfinder` to 0.5 as well and run `laravel permissions:ui`.
Nothing else changes in the application.

## 0.10.1 – 2026-12-22

### Fixed

- Deleting a role people hold works in either order: whoever clicks "Delete role" first and then types the password
  can confirm with "Really delete?". Until now the question was taken back as soon as the password field took the
  focus. Leaving the field for anything but the button still takes the question back. An application that published
  the pages runs `laravel permissions:ui` again.

## 0.10.0 – 2026-12-21

### Added

- `HasPermissions::sync_access(roles, permissions)` sets a holder's roles and direct permissions in one transaction and
  dispatches one `events::AccessChanged` with the roles and the direct permissions before and after, instead of
  `RolesChanged` and `DirectPermissionsChanged`. Where one decision sets both, what follows a change of someone's
  access runs once. It holds the roles' rows, then the holder, in the order `ensure_may_grant_to` holds them, so a
  check and the giving in one transaction can't deadlock; the event is dispatched in the transaction, so a listener
  that fails undoes the change. `sync_roles`, `sync_permissions` and their events stay as they were.

### Upgrading

- A new trait method can clash with a method of the same name on a holder type: see [UPGRADING.md](UPGRADING.md).

### Tests

- The list of roles and a role as JSON have query budgets, and the form of someone's access is counted for several
  roles too, so a query per row would show.
- The test of a change that comes between a check and the sync asserts that it waited for them, not only the end state.

### Dependencies

- `@inertiajs/react` 3.12 and TypeScript 7.1 for the pages' checks.

## 0.9.4 – 2026-12-20

### Documentation

- `ensure_may_grant_to` says why it holds the holder also with empty lists: every change of a holder then holds it
  before writing its row, the one order that can't deadlock on PostgreSQL. An application saves the query by not
  calling it for a change that leaves roles and permissions as they are. A test keeps it at one lock and nothing else.
- The crate's description on crates.io says what the package guards: its pages let nobody grant more than they hold.

## 0.9.3 – 2026-12-18

### Documentation

- The README is short: what the package does, a quick start, when to take spatie-laravel-permission instead, its status
  and a screenshot, with a note at the top that this is a community package, not made by Laravel. The reference moved to
  the guide on docs.rs (`docs/guide.md`, the crate documentation), whose examples compile as doctests; the steps for an
  update are in [UPGRADING.md](UPGRADING.md).
- The crate metadata links the documentation and says it is a community package.
- The quick start first names what the package needs, with Laravel for Rust 0.4 and Rust 1.99, and its steps run in
  the order shown.

## 0.9.2 – 2026-12-18

### Security

- `ensure_may_grant_to` holds the holder, after the roles and as the holder's changes do, before it reads what the
  holder has. Before, it read the holder unheld: a role another admin was taking away at the same moment counted as
  kept, so it was given back without checking that the admin holds what it grants. On MySQL the sync then read the
  roles as its transaction first saw them, found them unchanged and dispatched no `RolesChanged`, so an audit log
  missed the change; on MariaDB it failed with `500` (1020, "Record has changed since last read"). A change of the
  holder at the same moment now comes before the check or after the giving. Call it as the guide shows under
  [Giving and taking](https://docs.rs/laravel-rust-permissions/latest/laravel_rust_permissions/#giving-and-taking), in
  the transaction that gives, before `sync_roles`; the package's own pages do.

### Fixed

- On MySQL and MariaDB a change of a user's roles or permissions answers `404` when the user was deleted while it
  waited for the user's row, and writes nothing. Before, it wrote an entry for a user that was gone, or failed with
  `500` where the holder table has a foreign key. PostgreSQL holds the user with an advisory lock, which reads no row,
  so there the change behaves as before.

## 0.9.1 – 2026-12-17

### Security

- A role checked for giving can no longer gain a permission before it is given. `ensure_may_grant` and the
  changes that give roles hold the roles' rows for share, but read only their `id`; with few roles, MySQL answered
  that from the index on `name`, locked only the index, and a grant to one of the roles went through in between, so
  the holder got a permission nobody had checked. They now read a column outside every index, which locks the row.
  MariaDB and PostgreSQL weren't affected in our measurements, MariaDB only because its optimizer chose the primary
  key.

### Fixed

- Two changes of one holder's roles or direct permissions at the same moment run one after the other: two
  `sync_roles` or `sync_permissions` that gave the same entry, or one of them beside an `assign_role` or
  `give_permission`, failed with `500` on the holder table's unique index, on MariaDB on the rows that changed since
  the second one read them. On MySQL and MariaDB this holds for users, whose row in `users` the change locks; another
  kind of holder names only its two tables, so two changes of one of them at the same moment may still fail there,
  as before.
- On MySQL and MariaDB, `sync_roles` or `sync_permissions` of different holders without any entry yet may still fail
  on a deadlock when they run at the same moment, as before: a sync deletes what the holder holds when it runs, and
  on an empty holder that locks the gap where other holders' entries go. Such a failure changes nothing and can be
  repeated: run the sync in `db::transaction_with_attempts`.
- `assign_role` holds the role's row before the holder, as `sync_roles` does, so that it and a change of the role at
  the same moment don't wait on each other in a circle. It fails on `roles` with `UNKNOWN_ROLE` when the role was
  deleted since it was loaded, as `sync_roles` does, instead of on the holder table's foreign key.
  On MySQL and MariaDB one case now ends in a deadlock where 0.9.0 went through on MySQL: the application's own
  transaction has already changed or locked the user's row and then gives them a role, while another gives the same
  user that role and a third changes the role. The database aborts one of the three, which changes nothing: run it in
  `db::transaction_with_attempts`.

## 0.9.0 – 2026-12-17

The package runs on `laravel-rust` 0.4, which closes several request and WebSocket memory amplification paths.

### Upgrading

This release requires laravel-rust 0.4. Upgrade the application to laravel-rust 0.4 first and raise this dependency to
`0.9` in the same step: an application on laravel-rust 0.4 can't use a package built for 0.3. With `ui`, raise
`laravel-rust-wayfinder` to 0.4 as well and run `laravel permissions:ui`. The routes, the pages and the API stay the
same.

### Changed

- Requires `laravel-rust` 0.4, and with `ui` `laravel-rust-wayfinder` 0.4.

## 0.8.0 – 2026-12-15

A refused deletion of a role shows where its reason is, changes of a role from code at the same time wait for each
other instead of failing, and a page of holders with their roles reads the roles once.

### Upgrading

1. A deletion refused only for permissions of switched-off groups that the person deleting doesn't hold now fails on
   `switched_off`, not on `permissions`. A JSON client or a test that reads the error there reads it on
   `switched_off`; one refused for what the role grants stays on `permissions`.
2. If your own routes call `roles::edit`, pass the request as its third argument: the form needs to know who looks.
3. With `ui`, raise `laravel-rust-wayfinder` to 0.3.5 or newer, then run `laravel permissions:ui` and
   `laravel wayfinder:generate`: the role form and its props changed, and `assert_ui_current` fails until the
   application's copy is the new one.
4. A page that lists holders with their roles and loads every role anyway, such as to filter by, may take
   `Role::ids_of_holders` instead of `Role::of_holders` and find the roles in its own list: one query less.

### Added

- `Role::ids_of_holders` gives the ids of each holder's roles in one query that reads no role. `Role::of_holders`
  builds on it and still costs two.
- The role form gets `not_held`, the names of the role's permissions, granted or switched off, that the person looking
  doesn't hold, and a refused deletion names them.

### Changed

- `Role::grant`, `Role::revoke` and `Role::sync_permissions` lock the role's row first and read what it grants under
  that lock, as every other change of a role does: a change of the role at the same time waits for them, and
  `RoleUpdated` tells rightly what the role granted before. A role deleted meanwhile aborts with `404`.
- `Access::of` takes the user's roles from the roles it loads for the form instead of reading them a second time:
  four queries as before, the table of roles read once instead of twice.
- `HeldPermission` is a plain empty enum, without `#[non_exhaustive]`, as the framework's own markers are.
- With `ui`, the package needs `laravel-rust-wayfinder` 0.3.5 or newer.

### Fixed

- A deletion refused for permissions of switched-off groups that the person deleting doesn't hold shows at those
  permissions on the role's form, not at the others, and names them, as one refused for others names those.
- After a refused deletion, the role form's delete button asks again. It stayed on "Really delete?", so the next
  click sent the deletion once more.
- Granting a permission while `sync_permissions` gave the role the same one, or the other way round, failed on the
  unique index with a `500`, or told of a change that wasn't one.

## 0.7.2 – 2026-12-13

Saving a role costs as many queries however many permissions it grants, the application can check something of its
own under the lock of a role's row, and the role list says what a role stores of switched-off modules.

### Upgrading

1. With `ui`, run `laravel permissions:ui`, then `laravel wayfinder:generate`, after raising the version: the role
   list and its props changed, and `assert_ui_current` fails until the application's copy is the new one.

### Added

- `Role::change_as_checking` and `Role::delete_as_checking` change and delete a role as `change_as` and `delete_as`
  do, once a check of the application's own lets them, such as whether people hold the role. The check runs first,
  under the lock of the role's row that the change takes anyway, so what it reads stays true until the change is done
  and the application takes no lock of its own.
- The role list counts what a role stores of switched-off groups beside what it grants, as `switched_off` in its JSON
  and in the console's `permissions:roles`; the page shows "1 permission · 2 switched off" where it showed
  "1 permission" for a role that stores three.

### Changed

- Saving a role writes only what changed: one statement removes what it no longer grants, one adds what is new,
  instead of removing everything and adding each permission again with a query of its own (two on MySQL). Unchanged,
  a change from code costs 8 queries on PostgreSQL and 7 on MySQL, for a role with no permission as for one with five
  (14 and 19, 13 and 23 before); a change through the route 11 and 10 (17 and 22, 16 and 26 before). Saving forgets
  what holders were read to hold only when what the role grants changed. A name no module declares any more is still
  removed with the rest.
- A change or deletion locks the role's row once instead of twice, also through the routes.

### Fixed

- The pages take English for a language they have no texts in, whatever the locale is called. A locale named like a
  property every JavaScript object has, such as `constructor`, broke the page; a placeholder so named took the
  property's text.

## 0.7.1 – 2026-12-13

A security fix for applications that change roles from their own code.

### Security

- `Role::update_as`, `Role::change_as` and `Role::delete_as` read what the role grants before they locked it, and
  checked what `by` may take away against that. A permission someone else gave the role in between could so be taken
  away again by someone who doesn't hold it, and the event's `before` missed it. They now read and check under the lock
  of the role's row, as the routes always did. The routes weren't affected.

### Changed

- The events of a change, `RoleUpdated`'s `before` and `RoleDeleted`, tell the name the role has when it changes,
  read under the lock of its row, also when the role was loaded before someone renamed it.
- Each of the three says to change one role per transaction of your own: a second one in the same transaction takes
  the locks in the other order and may end as a deadlock with a change at the same time.
- The READMEs show their examples without the hidden lines that make them compile, which GitHub showed, the one in
  the upgrade notes too, which no doctest compiled any more. Those lines live in `docs/readme-examples.md` now, under
  the README's sections, which the doctests compile and a test keeps equal to both READMEs; the shared user model of
  the examples is one file under `docs/doctests`.
- The README's "From 0.6 to 0.7" adds that `roles::show` takes the request too, for an application that calls it
  itself.

## 0.7.0 – 2026-12-13

The menu entry and the list of messages come from `laravel-rust-support`, as in the other packages, and a browser
that opens a role lands on its form.

### Upgrading

Raise the version to `0.7`. With `ui`, run `laravel permissions:ui`, then `laravel wayfinder:generate`. A `match` on
`roles::RoleSort` needs a `_` arm, and a `MenuItem` is built with `MenuItem::new(..)` instead of a struct literal. The
README's "From 0.6 to 0.7" has the details.

### Changed

- `GET /roles/{role}` redirects a browser to the role's form instead of showing it as JSON; a client that asks for
  JSON still gets the role.
- `MenuItem` is `laravel_rust_support::MenuItem`, re-exported, with the same fields and `#[non_exhaustive]`.
  `laravel-rust-support` 0.1.2 is a dependency of every build now, not only with `ui`.
- `MESSAGES` and the message constants are written with `laravel_rust_support::messages!`: the same names and texts,
  with two equal texts refused when the crate compiles. Every message's documentation says to translate it by its
  name, as `MESSAGES` always did.
- `roles::RoleSort` and the marker `HeldPermission` are `#[non_exhaustive]`. `roles::RoleDirection` stays exhaustive:
  a list runs one of two ways.
- Changing or deleting a role from the application's own code locks its row before the lock of role changes, in the
  order the routes take them, so a change through the code and one through a route at the same time no longer end as
  a deadlock on PostgreSQL.
- Deleting a role and its form read what it stores once instead of twice.
- The README's examples and those in the documentation compile as doctests; comments end as sentences; the spelling
  is American, which CI and a test of the English texts now check, as `cargo shear` checks for unused dependencies.
- The README names the oldest laravel-rust-wayfinder it needs, 0.3.2.

## 0.6.1 – 2026-12-13

A security fix. The permissions of a switched-off group that a role or someone stores grant again once the group is
on, but giving and taking didn't count them: someone managing roles could give themselves a role carrying one they
don't hold, which then granted it as soon as the group was switched on, and could delete a role that took one from its
holders.

### Upgrading

Raise the version to `0.6.1`. A change that gives, deletes or takes such a permission without holding it is refused
now. With `ui`, run `laravel permissions:ui`, then `laravel wayfinder:generate`: the role form has a
new prop, `switched_off`, and the `access` that `UserAccess` gets a new field of the same name.

### Security

- `ensure_may_grant`, `ensure_may_grant_to`, deleting a role, `may_change` and `held_beyond` count the stored
  permissions of switched-off groups on both sides: what a role or account stores, and what the person changing it
  holds through roles or directly. A system role counts with every one of them.
- Deleting a role takes the lock that saving roles takes, on PostgreSQL. Two roles deleted at the same moment, through
  each of which the person deleting them holds a kept permission, can no longer take it together.

### Added

- The role form and `UserAccess` show the switched-off permissions a role or someone stores, ticked and locked under
  "Switched off", in English and German: the form neither gives nor takes them, and saving keeps them. The pages get
  them as `switched_off`.

## 0.6.0 – 2026-12-10

The pages' props are typed by the package: each page is a Rust struct that laravel-rust-wayfinder's
`wayfinder:generate` writes as TypeScript, and the pages read their props from `@/wayfinder/pages`. A minor release:
the pages `laravel permissions:ui` writes need the application to generate those types.

### Upgrading

1. Raise the version to `0.6`.
2. With `ui`: add `laravel-rust-wayfinder` 0.3 and register its `WayfinderServiceProvider`, if the application doesn't
   have it yet.
3. Run `laravel permissions:ui`, then `laravel wayfinder:generate`. Code of your own that imported `Permission` or
   `PermissionGroup` from `resources/js/vendor/permissions/types.ts` imports them from `@/wayfinder/pages`.

### Changed

- The `ui` feature brings laravel-rust-wayfinder 0.3 and `typescript` along. The role list and the role form are
  `#[derive(Page)]` structs, `vendor/permissions/roles/Index` and `vendor/permissions/roles/Form`; the list's rows and
  its sorting are `PermissionsRoleRow` and `PermissionsRoleQuery` in TypeScript. The props they send are the same as
  before.
- The pages and `UserAccess` import `Permission` and `PermissionGroup` from `@/wayfinder/pages`; the package no longer
  writes `resources/js/vendor/permissions/types.ts`, and `laravel permissions:ui` removes the copy an earlier version
  wrote.

## 0.5.3 – 2026-12-10

### Fixed

- The focus ring of a role in the list of roles is drawn in the solid colour of `--ring`, no longer at half its
  opacity, so it stands out from the page with the 3:1 that WCAG 2.2 (SC 1.4.11) asks of a focus indicator wherever
  `--ring` does, and inside the row, where the table no longer cuts it off. Run `laravel permissions:ui` after the
  update.

## 0.5.2 – 2026-12-10

### Changed

- The README says which catalog the check for a name declared twice sees: only the one given to the provider, not one
  bound with `app.bind`. Give the provider every group, on and off.
- A test holds that a system role grants nothing of a switched-off group either.

## 0.5.1 – 2026-12-10

### Added

- `Catalog::switched_off` declares groups that are switched off, such as those of a module the application can turn
  off: their permissions grant nothing and no form offers them, but saving keeps them stored, so they grant again
  once the group is back. Duplicate names across switched-on and switched-off groups stop the application from
  starting, as within one catalog.

### Fixed

- An application that switched a module off by leaving its group out of the catalog lost its permissions from every
  role and account saved meanwhile: saving a role (its page, its routes, `update_as`, `change_as`,
  `sync_permissions`) and `sync_permissions` of a holder replaced everything stored. Declare such a group with
  `switched_off` instead; saving keeps its permissions. A permission no group declares still goes with the next
  save.

## 0.5.0 – 2026-12-09

The package runs on laravel-rust 0.3, whose own database drivers replace sqlx.

### Upgrading

1. Upgrade the application to laravel-rust 0.3 first, as its `docs/upgrade.md` describes, and raise this dependency
   to `0.5` in the same step: the earlier releases of this package need laravel-rust 0.2.
2. Nothing changes in how you use the package. Its migrations take the framework's renamed `Transaction`
   and run unchanged, under the names they had, so `laravel migrate` runs none of them again.

### Added

- A `Permission` is an ability of the framework's: `request.authorize::<User, _, _>(VIEW_CONTACTS, ())`,
  `request.can(..)` and `user.can(VIEW_CONTACTS, ())` ask whether the user holds it, as `has_permission` does; a guest
  doesn't.
- `RequirePermission` logs why it refused at `DEBUG`: the holder's key, the permissions the route asks for and whether
  it needs all of them, to tell why someone doesn't see a page.

### Changed

- Requires laravel-rust 0.3.
- `laravel permissions:ui` and `assert_ui_current` come from `laravel-rust-support`, which all of this author's packages
  share, with the same messages. Where they differ: a file the command can't write, read or remove is an error line and
  exit code 1, as a missing component is, instead of failing the command; a file where the command needs a folder is
  named as in the way, instead of failing with "Not a directory"; a package folder that can't be read fails
  `assert_ui_current`, where it was passed over; a page reached through a symbolic link counts as outdated, as the
  command won't write through it.

### Semver

A minor release: the framework's types are part of the public API, and they are those of laravel-rust 0.3. Every
function of the package and its signature stay.

## 0.4.1 – 2026-12-09

### Documentation

- The README says under Limitations that the switch holds `true` or `false`: the framework counts any other
  value stored for `permissions` in the `features` table as on. Change it only through the package or `laravel::feature`.

## 0.4.0 – 2026-12-08

The role routes bring their guard with them. An application that mounted them without one left the list of roles
open to everyone signed in; now it can't mount them without saying who may manage roles.

### Upgrading

1. Raise the dependency to `0.4`.
2. Implement `RoleManager` for your user type, with the answer your guard gave until now:

   ```rust,ignore
   impl RoleManager for User {
       async fn may_manage_roles(&self) -> laravel::Result<bool> {
           self.has_permission(&MANAGE_ROLES).await
       }
   }
   ```

3. Mount `routes::<User>` and leave your own guard out:

   ```rust,ignore
   // before
   route.prefix("/admin").middleware(RequirePermission::<User>::new(MANAGE_ROLES)).group(laravel_rust_permissions::routes);
   // now
   route.prefix("/admin").group(laravel_rust_permissions::routes::<User>);
   ```

4. Call `menu().await?` where you called `menu()`.

### Added

- The trait `RoleManager` with `may_manage_roles`, which has no default.

### Changed

- `routes` is `routes::<U: RoleManager>` and mounts the framework's `Authenticate` and a check of `may_manage_roles`
  in front of every role route. A guest is sent to the login page; someone signed in who may not manage roles gets
  `404`, before the route reads its input.
- `menu()` is async, returns a `Result` and lists nothing while the package is switched off, whose pages answer `404`
  then. The switch is the framework's `RequireFeature`, in front of `Authenticate`.

## 0.3.3 – 2026-12-06

Changes to roles and to what someone holds are told as events, for an audit log or anything else that needs to know.

### Added

- The module `events`: `RoleCreated`, `RoleUpdated` and `RoleDeleted` with the role's name and permissions
  (`RoleState`) before and after; `RolesChanged` and `DirectPermissionsChanged` with the holder's `HolderTables`, key,
  and the roles or direct permissions before and after. Each is dispatched inside the transaction of the change, only
  when something changed, from the role pages and console commands as from `Role::create_as`, `update_as`,
  `change_as`, `delete_as`, `grant`, `revoke`, `sync_permissions` and the `HasPermissions` methods that give and take.
  A listener with `#[listener(at_dispatch)]` acts in that transaction: an error it returns undoes the change.

### Changed

- `Role::grant` and `Role::revoke` and the `HasPermissions` methods that give or take one role or permission run in a
  transaction of their own and read what was held before, one query more each, to tell whether anything changed.

### Semver

A patch release: the module and its types are new, the events `#[non_exhaustive]`; no signature changed.

## 0.3.2 – 2026-12-06

On MySQL and MariaDB role names tell case and accents apart, as on PostgreSQL and SQLite.

### Fixed

- On MySQL and MariaDB, a role's name tells case and accents apart, as on PostgreSQL and SQLite. The column took the
  table's collation, by default one that ignores both: a role "admin" next to "Admin" failed with a server error
  instead of being created, and the console commands that take a role by name found "Admin" when given "admin". A new
  migration gives `roles.name` the collation `utf8mb4_bin` on MySQL and MariaDB and changes nothing elsewhere; names
  that look alike stay taken, as the package checks them itself. Trailing spaces still count for nothing there, as
  `utf8mb4_bin` pads with spaces: `name = 'Sales '` finds "Sales". The package refuses such a name as taken anyway, on
  its pages, in its MCP tool and in the console. Run `laravel migrate`.

### Changed

- Tested on PostgreSQL, MySQL 8.4, MariaDB 11.8 and SQLite: CI runs the tests on all four, and so does
  `scripts/rust-like-ci.sh`.

## 0.3.1 – 2026-12-05

The TypeScript of what the pages show comes from the same types serde sends, for an application that types its pages
with laravel-rust-wayfinder.

### Added

- The `typescript` feature, off by default: `Access`, `PermissionGroup`, `Permission`, `Role`, `roles::RoleSort` and
  `roles::RoleDirection` implement `ts_rs::TS` (ts-rs 12). In TypeScript `Access` is called `UserAccess` and the role
  it offers `AccessRole`; timestamps are `string`.

### Semver

A patch release: the feature is new and off by default, the derives sit behind it, and without it the crate builds as
0.3.0 did; `cargo semver-checks` against 0.3.0 finds nothing, with and without the feature. With the feature on, ts-rs is
public API, so a new major version of ts-rs will come with a new minor version of this crate.

## 0.3.0 – 2026-12-05

Who changes roles, and what anyone holds, is in the types now: a request can't be taken for the console, and a permission read from the database is one the application declares.

### Changed

- **Breaking:** `PermissionsServiceProvider::new::<User>(catalog)` takes the application's user type, and `keep_for_self([..])` no longer does. The role routes ask that type who sends a request; without it the provider doesn't compile, where 0.1.1 to 0.2.2 refused every change with a server error at run time. Inside, who acts is an `Operator` that only the console commands can make, a super admin, or a holder bound by what they hold, instead of an `Option` whose `None` meant "may grant anything".
- **Breaking:** `HasPermissions::permissions()` and `direct_permissions()` return a `BTreeSet<Permission>`, `Role::permissions()` a `Vec<Permission>`, sorted by name, instead of names. They go through the catalog, so a permission no module declares any more is left out everywhere alike. Before, such a permission still counted as taken from a role, so saving a role that had one failed with `TAKING_EXCEEDS_OWN` for whoever didn't hold it, though the form didn't show it. `Role::permissions()` of a system role is the whole catalog.
- **Breaking:** `Permission` and `PermissionGroup` keep their fields to themselves: read them with `name()`, `label()` and `permissions()`, build a group with `PermissionGroup::new`. Two permissions with the same name are equal, whatever their labels.
- **Breaking:** what a request leaves out of a role, by [RFC 9110](https://www.rfc-editor.org/rfc/rfc9110#name-put) and [RFC 5789](https://www.rfc-editor.org/rfc/rfc5789): `POST` and `PUT` send a whole role, so they need `permissions`, `[]` for none; `PATCH` changes what it sends, so a role whose `permissions` it leaves out keeps them. Before, a request that left `permissions` out took every permission from the role, `PATCH` too. `null` is refused everywhere with `PERMISSIONS_AS_LIST`, where 0.2 took it for none. `RoleInput::permissions` is a `Vec<String>` that a request has to send; `roles::RoleForm::permissions` is a `Sometimes<Vec<String>>`. The package's form sends `[]` once every box is unticked: run `laravel permissions:ui`. A form of your own sends `permissions` as JSON, or the role keeps or refuses as above.
- **Breaking:** `has_permission`, `has_any_permission` and `has_all_permissions` answer `false` for a permission the catalog doesn't declare, whatever the database stores, as `permissions()` leaves it out. A permission the application uses but forgot to declare shows up as refused: add it to the catalog.
- **Breaking:** a permission declared twice in the catalog stops the application from starting, with a message that names it.
- **Breaking:** the handler `roles::show` takes only the role; a route of your own that calls it directly drops the catalog.
- The JSON of a system role lists its permissions sorted by name, like any other role's.

### Added

- `RoleChanges` and `Role::change_as`, a change that keeps the permissions it leaves out, for `PATCH` and for a tool that changes roles, such as one of an MCP server.
- `UNKNOWN_ROLE`, in `MESSAGES` as `permissions_unknown_role`, and `PERMISSIONS_AS_LIST`, as `permissions_permissions_as_list`: translate them as your other messages.

### Fixed

- `ensure_may_grant` and `ensure_may_grant_to` hold every role they are given until the transaction ends, also when a super admin gives it or the holder keeps it; before, they held only roles whose permissions they read. A role deleted since it was loaded now fails with `UNKNOWN_ROLE` on `roles` in them and in `sync_roles`, where giving it failed on the holder table's foreign key, a server error.

### Updating from 0.2

`cargo update` stays within 0.2. Raise the version in `Cargo.toml` to `0.3`; the compiler shows most of the rest. It doesn't show that JSON of `permissions()` lists objects instead of names, nor what a request without `permissions`, or with `null`, gets now. UPGRADING.md has the steps.

## 0.2.2 – 2026-12-05

### Security

- A role can't take a name that looks like another role's any more, such as "Аdmin" with a Cyrillic "А" next to "Admin", which someone giving roles couldn't tell apart. Names compare by their skeletons from [Unicode Technical Standard #39](https://www.unicode.org/reports/tr39/#Confusable_Detection) (data of Unicode 18), through the `unicode-security` crate, with spaces as a page shows them: none at either end and one between words, so "Admin " or "Admin" with a Braille blank is taken next to "Admin", and "Sales  Team" next to "Sales Team". A name that looks taken fails with `NAME_TAKEN`, as a name that is taken does. Creating and renaming roles read the names under a lock on PostgreSQL, so two roles saved at the same moment can't get round it either; on MySQL and MariaDB they can (README, Limitations).
- `ensure_may_grant` and `ensure_may_grant_to` hold the rows of the roles they check until the transaction ends, as `sync_roles` does, so a role can't change between the check and the giving when both run in one transaction. The README says to run them there; outside a transaction the lock ends with the check.

Two roles whose names look alike, saved before 0.2.2, both stay, but neither can be saved under its name any more, not even to change only what it grants: saving fails with `NAME_TAKEN`. Rename one of the two, in the role form or the database, and both save again.

### Added

- `permission!("crm.contacts.view")`, a permission whose label is the key of its translation, `permissions.crm.contacts.view`.

### Fixed

- The role list counts only permissions the application declares. A permission of a module the application no longer has stayed in the count, while it grants nothing.
- `permissions:assign-role`, `permissions:remove-role` and `permissions:show` say "No user has the id …" for a user that doesn't exist, instead of failing on the database's foreign key or showing nothing.
- The pages pick the plural form by the language's plural rules (`Intl.PluralRules`), and replace each placeholder by its whole name, so `:count` no longer replaces the start of `:counter`. A locale with an underscore, such as `pt_BR`, picks the rules of its language. Run `laravel permissions:ui` after updating.

## 0.2.1 – 2026-12-05

### Security

- Changing or deleting a role on the role routes no longer slips past the password when someone is given the role at the same moment. They asked whether anyone holds the role before their transaction and without a lock, so a role given in between changed without confirmation, and its new holder gained what nobody confirmed. Now they lock the role's row and ask again in the transaction that changes it: a giving that comes first is counted once it commits and the change then asks for `current_password`; one that comes later waits until the change is done.
- A `current_password` sent to `PUT` or `DELETE` on a role is checked even where the change wouldn't need it, so a client that sends it along isn't asked for it again when someone is given the role meanwhile. A wrong one fails on `current_password` as it does where it's needed. Two applications notice: one that removed `ConvertEmptyStringsToNull` sends an empty password field as `""`, which now fails as a wrong password even when only renaming a role someone holds (keep the middleware, or leave the field out when it's empty); and one without `.confirm_passwords_with(..)` now answers a sent password with the server error that names the missing call, also for a role nobody holds.
- `HasPermissions::sync_roles` holds the rows of the roles it gives before it touches the holder's own, so it waits for such a change instead of meeting it halfway.
- Changing or deleting a role that was deleted while the change waited for its lock answers `404`. Before, a change failed with a server error, and a second deletion reported success though it deleted nothing.

## 0.2.0 – 2026-12-05

Changing what anyone may do through a role takes the password of whoever changes it, as giving roles and permissions does elsewhere in an application.

### Changed

- **Breaking:** on the role routes, changing the permissions of a role someone holds, or deleting such a role, needs `current_password`. The application checks it: register the provider with `.confirm_passwords_with(..)` and a `PasswordConfirmation` of your own, with your limit on wrong guesses. Without it those changes fail with a server error. A missing password fails on `current_password` with `PASSWORD_REQUIRED`. Renaming a role, saving the same permissions, and changing a role nobody holds need none.
- "Someone" is a user, or a holder of a kind the application names with `.other_holders([..])`, such as a service account with tables of its own.
- **Breaking:** `roles::update` takes a `ValidRequest<RoleForm>`: the fields of `RoleInput` with the same rules, and `current_password`. `RoleInput` itself is unchanged, and `Role::create_as`, `update_as` and `delete_as` ask for no password; whoever calls them decides.
- **Breaking:** `roles::destroy` takes a `ValidRequest<RoleDeletion>`, the body of the `DELETE` with `current_password`.
- `PermissionsServiceProvider` is no longer `UnwindSafe` nor `RefUnwindSafe`, as it holds the application's `PasswordConfirmation`.
- The role form shows a password field for a role someone holds (page prop `held`), and deleting sends it along. The delete button is locked while the deletion is on its way, so a second click sends nothing. Run `laravel permissions:ui` after updating.

### Added

- `PasswordConfirmation`, `PermissionsServiceProvider::confirm_passwords_with` and `other_holders`, `roles::RoleForm`, `roles::RoleDeletion`, `PASSWORD_REQUIRED` (in `MESSAGES` as `permissions_password_required`).

### Updating from 0.1

`cargo update` stays within 0.1. Raise the version in `Cargo.toml` to `0.2`, register `.confirm_passwords_with(..)` (and `.other_holders([..])` for other kinds of holders), translate `permissions_password_required`, and with `ui` run `laravel permissions:ui`. UPGRADING.md has the steps.

## 0.1.1 – 2026-12-05

A security release: update from 0.1.0.

### Security

- The role routes no longer let a role manager grant themselves everything. Without `keep_for_self::<User>(..)` they took every request for the console, which may grant anything, so whoever could manage roles could give their own role every permission. Now they answer a change with a server error that names the missing call, and a guest gets 401 there even where the application mounts them without a guard. This only refuses what was a free pass; register the provider with `keep_for_self::<User>([..])` (`[]` keeps nothing for yourself), as the README now says is required.
- `RequirePermission::any([])` and `all([])` let nobody through and answer with a server error. Before, `all([])` let every signed-in user through and `any([])` every super admin.

### Added

- `MESSAGES`, the package's errors with a name each (`permissions_name_taken`, …), for the application's translations.
- `INVISIBLE_CHARACTERS`, the error on a role name with control or invisible characters, which until now had no constant.

### Fixed

- The README's steps work in a new application: they add the framework's `features` table, which the routes' switch needs, and show `HasPermissions` for a `u64` id and without super admins.

## 0.1.0 – 2026-12-04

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
