# Laravel Rust Permissions

Rollen und Rechte für Anwendungen mit [Laravel for Rust](https://github.com/laravel/rust-framework): Rechte im Code,
Rollen in der Datenbank, und die Seiten und Routen des Pakets vergeben nicht mehr, als der Vergebende selbst hat.

Das ist ein Community-Paket. Laravel stellt es nicht her, pflegt es nicht und befürwortet es nicht.

[![crates.io](https://img.shields.io/crates/v/laravel-rust-permissions.svg)](https://crates.io/crates/laravel-rust-permissions)
[![docs.rs](https://img.shields.io/docsrs/laravel-rust-permissions)](https://docs.rs/laravel-rust-permissions)
[![CI](https://github.com/bastianhenneberg/laravel-rust-permissions/actions/workflows/ci.yml/badge.svg)](https://github.com/bastianhenneberg/laravel-rust-permissions/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/crates/l/laravel-rust-permissions.svg)](LICENSE)

[English](README.md)

![Das Formular einer Rolle: ihre Rechte in Gruppen und das Passwort, weil die Rolle vergeben ist](https://raw.githubusercontent.com/bastianhenneberg/laravel-rust-permissions/main/docs/images/role-form.png)

- **Rechte im Code.** Eine `Permission` ist eine `const` neben dem Code, den es schützt, ein vertippter Name der
  Konstante kompiliert also nicht. Den Text darin schreibst du einmal richtig.
- **Rollen in der Datenbank**, gehalten von Benutzern und anderen Arten von Inhabern, etwa Dienstkonten. Ein
  Super-Admin hat alles.
- **Keine Rechteausweitung über seine Seiten und Routen.** Wer ein Recht vergibt, das er nicht hat, oder eines wegnimmt,
  das er nicht hat, bekommt einen Fehler am Feld; eigener Code prüft dasselbe mit `ensure_may_grant`.
- **Namen, die niemand verwechselt.** Eine Rolle bekommt keinen Namen, der wie ein anderer aussieht, etwa „Аdmin" mit
  kyrillischem „А".
- **Middleware und die Fähigkeiten des Frameworks**, sodass `RequirePermission` und `request.authorize` beide ein Recht
  nehmen.
- **Eine Abfrage** für die Rechte eines Inhabers, gemerkt für den Rest der Anfrage.
- **Ereignisse** für ein Audit-Protokoll und Konsolenbefehle, um den ersten Verwalter einzurichten.
- **Seiten** für Inertia und React mit dem Feature `ui`; ohne das Feature antworten dieselben Routen mit JSON.

## Schnellstart

Laravel for Rust 0.5 · Rust 1.99. Du brauchst einen Datenbanktreiber, die Tabelle `features` des Frameworks
(`laravel::feature::table!()`), die eine neue Anwendung nicht hat, ein User-Model, das `HasPermissions` implementiert,
und `CurrentPassword`, die eigene Prüfung des Passworts, bevor sich eine Rolle ändert, die jemand hat. Für die Seiten
(`ui`) brauchst du Inertia mit React, `laravel-rust-wayfinder` 0.5 mit seinem Provider, die shadcn/ui-Komponenten, die
`laravel permissions:ui` nennt, und eine eigene `DataTable`-Komponente, die die Seiten über
`<PermissionsUi DataTable={…}>` bekommen.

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

Die Rechte gehen in Gruppen an den Provider:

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
laravel permissions:ui       # schreibt die Seiten nach resources/js
laravel wayfinder:generate   # schreibt die Prop-Typen der Seiten
laravel migrate
```

Die [Anleitung auf docs.rs](https://docs.rs/laravel-rust-permissions) richtet alles Schritt für Schritt ein (auf
Englisch): den Benutzer, die Routen, die Seiten, das Vergeben von Rollen in eigenen Handlern, die JSON-Routen und die
Konsole.

## Warum dieses Paket und nicht spatie-laravel-permission

[`spatie-laravel-permission`](https://crates.io/crates/spatie-laravel-permission) überträgt Spaties PHP-Paket nach
Rust, mit seinen Tabellen, Guards und Teams. Nimm es, wenn du eine Datenbank mit einer PHP-Anwendung teilst oder Teams
oder mehrere Guards brauchst; dieses Paket hat beides nicht.

Dieses Paket geht einen anderen Weg:

- Rechte sind Konstanten, die der Compiler prüft, keine Namen in einer Tabelle.
- Wer Rollen oder Rechte vergibt, kann nicht mehr vergeben, als er hat: auf den Seiten, als JSON und über
  `ensure_may_grant` im eigenen Code. Dort prüfst du mit `ensure_may_grant_to` und vergibst mit `sync_access` in einer
  Transaktion, die Prüfung zuerst, wie die
  [Anleitung zeigt](https://docs.rs/laravel-rust-permissions/latest/laravel_rust_permissions/#giving-and-taking).
- Es bringt Seiten für Rollen, Ereignisse für ein Audit-Protokoll und lehnt verwechselbare Namen ab.

## Stand

Früh und in Bewegung mit Laravel for Rust (0.x). Eine Minor-Version kann bestehenden Code brechen; jeder Bruch steht im
[CHANGELOG](CHANGELOG.md), mit den Schritten zum Umstieg. Sicherheitskorrekturen gibt es für die neueste Minor-Version:
Sicherheitslücken bitte vertraulich melden, wie in [SECURITY.md](SECURITY.md) beschrieben.

## Lizenz

MIT, siehe [LICENSE](LICENSE).
