# Laravel Rust Permissions

Rollen und Rechte für Anwendungen mit [Laravel for Rust](https://github.com/laravel/rust-framework): Rechte im Code,
Rollen in der Datenbank, und niemand vergibt mehr, als er selbst hat.

Das ist ein Community-Paket. Laravel stellt es nicht her, pflegt es nicht und empfiehlt es nicht.

[![crates.io](https://img.shields.io/crates/v/laravel-rust-permissions.svg)](https://crates.io/crates/laravel-rust-permissions)
[![docs.rs](https://img.shields.io/docsrs/laravel-rust-permissions)](https://docs.rs/laravel-rust-permissions)
[![CI](https://github.com/bastianhenneberg/laravel-rust-permissions/actions/workflows/ci.yml/badge.svg)](https://github.com/bastianhenneberg/laravel-rust-permissions/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/crates/l/laravel-rust-permissions.svg)](LICENSE)

[English](README.md)

- **Rechte im Code.** Ein `Permission` ist eine `const` neben dem Code, den es schützt, ein Tippfehler kompiliert also
  nicht.
- **Rollen in der Datenbank**, gehalten von Benutzern und anderen Arten von Inhabern, etwa Dienstkonten. Ein
  Super-Admin hat alles.
- **Keine Rechteausweitung.** Wer ein Recht vergibt, das er nicht hat, oder eines wegnimmt, das er nicht hat, bekommt
  einen Fehler am Feld.
- **Namen, die niemand verwechselt.** Eine Rolle bekommt keinen Namen, der wie ein anderer aussieht, etwa „Аdmin" mit
  kyrillischem „А".
- **Middleware und die Fähigkeiten des Frameworks**, sodass `RequirePermission` und `request.authorize` beide ein Recht
  nehmen.
- **Eine Abfrage** für die Rechte eines Inhabers, gemerkt für den Rest der Anfrage.
- **Ereignisse** für ein Audit-Protokoll und Konsolenbefehle, um den ersten Verwalter einzurichten.
- **Seiten** für Inertia und React mit dem Feature `ui`; ohne antworten dieselben Routen mit JSON.

## Schnellstart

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

Die Rechte gehen in Gruppen an den Provider:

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
laravel permissions:ui   # schreibt die Seiten nach resources/js
laravel migrate
```

`User` implementiert `HasPermissions`, und `CurrentPassword` ist die eigene Prüfung des Passworts, bevor sich eine Rolle
ändert, die jemand hat. Die [Anleitung auf docs.rs](https://docs.rs/laravel-rust-permissions) richtet alles Schritt für
Schritt ein (auf Englisch): den Benutzer, die Routen, die Seiten, das Vergeben von Rollen in eigenen Handlern, die
JSON-Routen und die Konsole.

## Warum dieses Paket und nicht spatie-laravel-permission

[`spatie-laravel-permission`](https://crates.io/crates/spatie-laravel-permission) überträgt Spaties PHP-Paket nach
Rust, mit seinen Tabellen, Guards und Teams. Nimm es, wenn du eine Datenbank mit einer PHP-Anwendung teilst oder Teams
oder mehrere Guards brauchst; dieses Paket hat beides nicht.

Dieses Paket geht einen anderen Weg:

- Rechte sind Konstanten, die der Compiler prüft, keine Namen in einer Tabelle.
- Wer Rollen oder Rechte vergibt, kann nicht mehr vergeben, als er hat: auf den Seiten, als JSON und über
  `ensure_may_grant` im eigenen Code.
- Es bringt Seiten für Rollen, Ereignisse für ein Audit-Protokoll und lehnt verwechselbare Namen ab.

## Stand

Früh und in Bewegung mit Laravel for Rust (0.x). Eine Minor-Version kann bestehenden Code brechen; jeder Bruch steht im
[CHANGELOG](CHANGELOG.md), mit den Schritten zum Umstieg. Sicherheitskorrekturen gibt es für die neueste Minor-Version:
Sicherheitslücken bitte vertraulich melden, wie in [SECURITY.md](SECURITY.md) beschrieben.

## Lizenz

MIT, siehe [LICENSE](LICENSE).
