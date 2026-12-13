# Laravel Rust Permissions

Rechte stehen in deinem Code, Rollen in der Datenbank, und ein Benutzer hält Rechte über seine Rollen und direkt. Niemand vergibt mehr, als er selbst hat, und niemand nimmt weg, was er selbst nicht hat.

Rollen und Rechte für Anwendungen mit [Laravel for Rust](https://laravel.com/rust/docs), im Geist von [`spatie/laravel-permission`](https://github.com/spatie/laravel-permission).

Das ist ein Community-Paket. Laravel stellt es nicht her, pflegt es nicht und empfiehlt es nicht. English: [README.md](https://github.com/bastianhenneberg/laravel-rust-permissions/blob/main/README.md).

**Frühe Version.** Dieses Paket ist jung, seine API kann sich bis 1.0 noch ändern. Die Versionen folgen semver: Eine Änderung, die bestehenden Code bricht, kommt mit einer neuen Minor-Version (0.x) und einem Eintrag in CHANGELOG.md. Es ist bereits in einer echten Anwendung im Einsatz. Sicherheitslücken bitte vertraulich melden, wie in [SECURITY.md](https://github.com/bastianhenneberg/laravel-rust-permissions/blob/main/SECURITY.md) beschrieben.

```rust,no_run
# #[laravel::model::model]
# #[derive(laravel::auth::Authenticatable)]
# pub struct User {
#     pub id: i64,
#     #[auth(username)]
#     pub name: String,
#     #[serde(skip)]
#     pub password: laravel::hash::PasswordHash,
#     #[serde(skip)]
#     pub remember_token: Option<laravel::auth::RememberToken>,
#     #[default]
#     pub is_super_admin: bool,
# }
# impl laravel_rust_permissions::HasPermissions for User {
#     fn permission_holder_id(&self) -> i64 { self.id }
# }
# mod contacts { pub async fn index() -> &'static str { "" } }
# async fn example(user: User) -> laravel::Result<()> {
use laravel_rust_permissions::{HasPermissions, Permission, RequirePermission};

pub const VIEW_CONTACTS: Permission = Permission::new("crm.contacts.view", "View contacts");

# laravel::Application::configure().with_routing(|routing, _| {
#     routing.web(|route| {
route.get("/contacts", contacts::index).middleware(RequirePermission::<User>::new(VIEW_CONTACTS));
#     });
# });

if user.has_permission(&VIEW_CONTACTS).await? {
    // ...
}
# Ok(())
# }
# fn main() {}
```

- **Rechte im Code.** Ein `Permission` ist eine `const` neben dem Code, den sie schützt. Ein Tippfehler kompiliert nicht, und ein Recht, das niemand deklariert hat, lässt sich nicht vergeben.
- **Rollen in der Datenbank.** Anlegen, umbenennen und löschen auf den Seiten des Pakets, als JSON oder in der Konsole. Systemrollen lassen sich nicht ändern.
- **Namen, die niemand verwechselt.** Eine Rolle bekommt keinen Namen, der wie der einer anderen aussieht, etwa „Аdmin“ mit kyrillischem „А“ neben „Admin“ (Unicode Technical Standard #39).
- **Keine Ausweitung.** Wer ein Recht vergibt, das er nicht hat, oder eines wegnimmt, das er nicht hat, bekommt einen Fehler am Feld. Ein Super-Admin hat alles.
- **Eine Abfrage je Anfrage.** Die Rechte eines Inhabers werden einmal gelesen und für den Rest der Anfrage gemerkt; jede Änderung vergisst sie wieder.
- **Seiten im Aussehen deiner Anwendung.** Mit dem Feature `ui` Inertia-Seiten für Rollen, die Vite mit deinen eigenen baut.

## Voraussetzungen

- Rust 1.99 oder neuer
- `laravel-rust` 0.3 mit einem Datenbanktreiber
- Eine Tabelle `users` mit `id`, auf die `user_roles` und `user_permissions` zeigen. Getestet sind PostgreSQL, MySQL 8.4, MariaDB 11.8 und SQLite.
- Mit `ui`: `laravel-rust-wayfinder` 0.3.2 oder neuer in der Anwendung, mit angemeldetem `WayfinderServiceProvider`, für die Typen der Seiten.

| Feature | Standard | Was es tut |
| --- | --- | --- |
| `ui` | nein | Die Seiten zur Verwaltung von Rollen, mit Inertia gerendert, und `laravel permissions:ui`. Ohne es antworten dieselben Routen mit JSON. Es bringt `typescript` mit. |
| `typescript` | nein | `ts_rs::TS` für die Typen, die Seiten zeigen, etwa `Access`, damit auch eine eigene Seite getypt ist, die sie weiterreicht (siehe [TypeScript](#typescript)). |

## 1. Installieren

```sh
cargo add laravel-rust-permissions                # Kern und JSON-Routen
cargo add laravel-rust-permissions --features ui  # mit den Seiten
```

Mit `ui` danach `laravel permissions:ui` ausführen: Der Befehl schreibt die Seiten nach `resources/js` (siehe [Seiten](#seiten)).

Die Seiten bauen auf den [shadcn/ui](https://ui.shadcn.com)-Komponenten deiner Anwendung auf: `alert`, `badge`, `button`, `checkbox`, `field` und `input`. Fehlt eine, schreibt der Befehl nichts und nennt die, die du hinzufügen musst:

```sh
npx shadcn@latest add alert badge button checkbox field input
```

## 2. Provider registrieren

Deklariere deine Rechte in Gruppen und gib sie dem Provider:

```rust,no_run
# #[laravel::model::model]
# #[derive(laravel::auth::Authenticatable)]
# pub struct User {
#     pub id: i64,
#     #[auth(username)]
#     pub name: String,
#     #[serde(skip)]
#     pub password: laravel::hash::PasswordHash,
#     #[serde(skip)]
#     pub remember_token: Option<laravel::auth::RememberToken>,
#     #[default]
#     pub is_super_admin: bool,
# }
# impl laravel_rust_permissions::HasPermissions for User {
#     fn permission_holder_id(&self) -> i64 { self.id }
# }
# impl laravel_rust_permissions::RoleManager for User {
#     async fn may_manage_roles(&self) -> laravel::Result<bool> { Ok(true) }
# }
# pub const VIEW_CONTACTS: laravel_rust_permissions::Permission = laravel_rust_permissions::Permission::new("crm.contacts.view", "View contacts");
# pub const DELETE_CONTACTS: laravel_rust_permissions::Permission = laravel_rust_permissions::Permission::new("crm.contacts.delete", "Delete contacts");
# pub const MANAGE_ROLES: laravel_rust_permissions::Permission = laravel_rust_permissions::Permission::new("admin.roles.manage", "Manage roles");
# struct CurrentPassword;
# impl laravel_rust_permissions::PasswordConfirmation for CurrentPassword {
#     async fn confirm(&self, _: &laravel::http::Request, _: &laravel::hash::Password) -> laravel::Result<()> { Ok(()) }
# }
# use laravel::Application;
# async fn example() -> laravel::Result<()> {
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
# ;
# Ok(())
# }
# fn main() {}
```

`new::<User>` nennt deinen Benutzertyp: Die Rollen-Routen fragen ihn, wer eine Rolle ändert, und lehnen ab, mehr zu vergeben oder zu nehmen, als diese Person hat; ein Gast bekommt 401. Ohne Benutzertyp kompiliert der Provider nicht, so wird keine Anfrage je für die Konsole gehalten, die alles vergeben darf. Ein Recht, das im Katalog doppelt deklariert ist, hält die Anwendung beim Start an.

`keep_for_self` nennt die Rechte, die sich niemand selbst nehmen kann. So sperrt sich niemand aus der Rollenverwaltung aus; lässt du es weg, behält niemand etwas für sich.

Ein Modul, das deine Anwendung abschalten kann, behält seine Rechte mit `switched_off` deklariert: `Catalog::new([CRM]).switched_off([INVOICES])`. Solange eine Gruppe abgeschaltet ist, gewähren ihre Rechte nichts und kein Formular bietet sie an; das Speichern einer Rolle oder der Rechte einer Person lässt sie aber gespeichert, sodass sie wieder gewähren, sobald die Gruppe wieder zu den Gruppen des Katalogs gehört. Ein Recht, das keine Gruppe deklariert, weder an noch aus, verschwindet beim nächsten Speichern; ein später neu deklarierter Name gewährt so nie über einen alten Eintrag. Zum Umschalten zur Laufzeit binde den Katalog, den der Provider auflöst: `app.bind(async |_app| Ok(Catalog::new(on).switched_off(off)))`. Gib dem Provider selbst jede Gruppe, ob an oder aus: Seine Prüfung auf doppelt deklarierte Namen sieht nur diesen Katalog, keinen, den du bindest.

Ein Recht, dessen Bezeichnung der Schlüssel seiner Übersetzung ist, geht mit `permission!` kürzer: `permission!("crm.contacts.view")` ist `Permission::new("crm.contacts.view", "permissions.crm.contacts.view")`.

Auch `confirm_passwords_with` ist Pflicht: Wer die Rechte einer vergebenen Rolle ändert oder sie löscht, ändert, was ihre Inhaber dürfen. Deshalb verlangen die Rollen-Routen dafür das Passwort dieser Person in `current_password`, damit ein Fremder am offenen Bildschirm nichts vergibt. Die Prüfung gehört deiner Anwendung, mit ihrer eigenen Grenze für Fehlversuche:

```rust,no_run
# #[laravel::model::model]
# #[derive(laravel::auth::Authenticatable)]
# pub struct User {
#     pub id: i64,
#     #[auth(username)]
#     pub name: String,
#     #[serde(skip)]
#     pub password: laravel::hash::PasswordHash,
#     #[serde(skip)]
#     pub remember_token: Option<laravel::auth::RememberToken>,
#     #[default]
#     pub is_super_admin: bool,
# }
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

        // Vor der langsamen Prüfung gezählt, damit gleichzeitig geschickte Versuche nicht alle durchrutschen.
        rate_limit::attempt(&key, limit).await??;
        if !hash::check(password, &user.password).await {
            invalid!(current_password => "The password is incorrect.");
        }

        rate_limit::clear(&key).await
    }
}
# fn main() {}
```

`attempt` zählt jeden Versuch, auch den richtigen, und `clear` vergisst sie, sobald das Passwort stimmt. Würden nur falsche Versuche nach der Prüfung gezählt, kämen gleichzeitig geschickte Versuche alle durch, solange der erste noch geprüft wird.

Ohne `confirm_passwords_with` scheitern diese Änderungen mit einem Serverfehler. Umbenennen und Rollen, die niemand hat, brauchen kein Passwort. Die Funktionen wie `Role::update_as` fragen nicht: Darüber entscheidet, wer sie aufruft.

„Vergeben“ heißt: an Benutzer oder an Inhaber einer anderen Art, die du nennst, etwa Dienstkonten mit [eigenen Tabellen](#4-benutzer-anbinden). Hat nur ein Dienstkonto die Rolle, fragt sie ebenfalls nach dem Passwort, sobald du `.other_holders([SERVICE_ACCOUNT_TABLES])` ergänzt. Eine Art, die du nicht nennst, zählt nicht.

## 3. Migrieren

Der Schalter der Routen (siehe [Einschalten](#6-einschalten)) ist ein Feature-Flag. Es liegt in der Tabelle `features` des Frameworks, die eine neue Anwendung nicht hat; ohne sie antworten die Rollen-Routen mit 500. Lege dafür eine Migration an, falls deine Anwendung noch keine hat:

```rust,no_run
// database/migrations/2026_01_01_000000_create_features_table.rs
laravel::feature::table!();
```

Dann migrieren:

```sh
laravel migrate
```

Das legt `features` an und die Tabellen des Pakets: `roles`, `role_permissions`, `user_roles` und `user_permissions`.

## 4. Benutzer anbinden

Implementiere `HasPermissions` für dein Benutzermodell:

```rust,no_run
# #[laravel::model::model]
# #[derive(laravel::auth::Authenticatable)]
# pub struct User {
#     pub id: i64,
#     #[auth(username)]
#     pub name: String,
#     #[serde(skip)]
#     pub password: laravel::hash::PasswordHash,
#     #[serde(skip)]
#     pub remember_token: Option<laravel::auth::RememberToken>,
#     #[default]
#     pub is_super_admin: bool,
# }
use laravel_rust_permissions::HasPermissions;

impl HasPermissions for User {
    fn permission_holder_id(&self) -> i64 {
        self.id
    }
}
# fn main() {}
```

`permission_holder_id` ist ein `i64`, so speichern es die Tabellen des Pakets. Ist deine `id` ein `u64` wie in einer neuen Anwendung, gib `self.id.cast_signed()` zurück: Ein Datenbankschlüssel passt hinein.

Ein Super-Admin hat jedes Recht, egal was seine Rollen sagen. Ohne Super-Admins lass `is_super_admin` weg wie oben: Dann ist niemand einer. Mit einer Spalte dafür gib sie zurück:

```rust,no_run
# #[laravel::model::model]
# #[derive(laravel::auth::Authenticatable)]
# pub struct User {
#     pub id: i64,
#     #[auth(username)]
#     pub name: String,
#     #[serde(skip)]
#     pub password: laravel::hash::PasswordHash,
#     #[serde(skip)]
#     pub remember_token: Option<laravel::auth::RememberToken>,
#     #[default]
#     pub is_super_admin: bool,
# }
# impl laravel_rust_permissions::HasPermissions for User {
#     fn permission_holder_id(&self) -> i64 { self.id }
    fn is_super_admin(&self) -> bool {
        self.is_super_admin
    }
# }
# fn main() {}
```

Eine andere Art von Inhaber, etwa ein Dienstkonto, bringt zwei eigene Tabellen mit und gibt sie aus `holder_tables` zurück.

## 5. Was nur deine Anwendung weiß

Deine Rechte, und wer Rollen verwalten darf: `RoleManager` fragt deinen Benutzertyp, und ohne seine Antwort lassen sich die Routen nicht einhängen. Sie bringen ihre Prüfung mit, `Authenticate` für Gäste und `404` für alle, die `may_manage_roles` abweist; hänge sie also unter das Präfix deiner Wahl:

```rust,no_run
# #[laravel::model::model]
# #[derive(laravel::auth::Authenticatable)]
# pub struct User {
#     pub id: i64,
#     #[auth(username)]
#     pub name: String,
#     #[serde(skip)]
#     pub password: laravel::hash::PasswordHash,
#     #[serde(skip)]
#     pub remember_token: Option<laravel::auth::RememberToken>,
#     #[default]
#     pub is_super_admin: bool,
# }
# impl laravel_rust_permissions::HasPermissions for User {
#     fn permission_holder_id(&self) -> i64 { self.id }
# }
# pub const MANAGE_ROLES: laravel_rust_permissions::Permission = laravel_rust_permissions::Permission::new("admin.roles.manage", "Manage roles");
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

## 6. Einschalten

Die Routen antworten, solange das Feature-Flag `permissions` an ist, und das ist es von Anfang an. Schaltest du es aus, antworten die Seiten mit 404, und jede Rechteprüfung läuft weiter:

```rust,no_run
# async fn example() -> laravel::Result<()> {
laravel::feature::deactivate(laravel_rust_permissions::administration).await?;
# Ok(())
# }
# fn main() {}
```

`laravel_rust_permissions::menu().await?` liefert die Seiten des Pakets für dein Menü, mit Textschlüssel, Link und Flag, als `laravel_rust_support::MenuItem`, dem Typ, mit dem jedes Laravel-for-Rust-Paket seine Seiten nennt, und keine, solange das Paket ausgeschaltet ist. Zeige sie allen, denen `may_manage_roles` ja sagt.

## Seiten

Mit dem Feature `ui` kommen die Seiten mit der Crate. Führe `laravel permissions:ui` nach der Installation und nach jedem Update aus: Der Befehl schreibt sie nach `resources/js/pages/vendor/permissions` und `resources/js/vendor/permissions`, ersetzt, was eine frühere Version dort geschrieben hat, und Vite baut sie mit deinen eigenen Seiten. Checke die Dateien ein.

Der Befehl ersetzt und entfernt nur Dateien, die mit seiner Zeile `// Generated by laravel-rust-permissions …` beginnen. Eine eigene Datei, wo eine Seite hingehört, oder ein symbolischer Link auf dem Weg dorthin hält ihn an, bevor er etwas schreibt, mit einer Meldung, die den Pfad nennt; eine eigene Datei in diesen Ordnern bleibt, wo sie ist.

Damit kein Update unbemerkt bleibt, schreib einen Test:

```rust,no_run
#[test]
fn the_pages_of_the_packages_are_current() {
    laravel_rust_permissions::assert_ui_current("resources/js");
}
```

Solange die Kopie nicht zur Crate passt, scheitert er mit einer Meldung, die die Dateien nennt und mit ``Run `laravel permissions:ui`.`` endet.

Die Seiten lesen ihre Props aus `@/wayfinder/pages`, das `laravel wayfinder:generate` aus den Rust-Typen des Pakets schreibt, und ebenso `UserAccess` die Gruppen der Rechte. Führe es nach `laravel permissions:ui` aus.

Die Seiten importieren die Komponenten von shadcn/ui aus `@/components/ui`, wo shadcn sie in jeder Anwendung ablegt, und bringen Seitenkopf und Formularabschnitte selbst mit. Ihre Listen zeichnet die Tabelle deiner Anwendung, damit sie aussehen wie alle deine Listen: Rendere die Seiten des Pakets in `PermissionsUi` und gib ihm deine Tabelle.

```tsx
import { PermissionsUi } from '@/vendor/permissions/ui';

<PermissionsUi DataTable={DataTable}>{page}</PermissionsUi>
```

`DataTable` bekommt `PermissionsTableProps` aus derselben Datei: Spalten, Zeilen, eine Beschriftung, den Text für keine Zeilen und die Abfrage, nach der der Server sortiert. Außerdem brauchen die Seiten `react` 19 und `@inertiajs/react` 3.

Nach einer Änderung flasht das Paket einen Toast, `flash.toast`, dessen `message` ein Schlüssel seiner Texte ist, etwa `permissions.roles.saved`. Ein Toast erscheint auf der Seite, zu der die Änderung führt, deshalb liegen nur die Texte der Toasts in `@/vendor/permissions/toasts` (`toasts`, nach Sprache), klein genug, um mit jeder Seite zu laden; die übrigen Texte kommen mit den Seiten. Schlag den Schlüssel eines Toasts dort nach, wenn deine Übersetzungen keinen haben.

## Rechte prüfen

```rust,no_run
# #[laravel::model::model]
# #[derive(laravel::auth::Authenticatable)]
# pub struct User {
#     pub id: i64,
#     #[auth(username)]
#     pub name: String,
#     #[serde(skip)]
#     pub password: laravel::hash::PasswordHash,
#     #[serde(skip)]
#     pub remember_token: Option<laravel::auth::RememberToken>,
#     #[default]
#     pub is_super_admin: bool,
# }
# impl laravel_rust_permissions::HasPermissions for User {
#     fn permission_holder_id(&self) -> i64 { self.id }
# }
# pub const VIEW_CONTACTS: laravel_rust_permissions::Permission = laravel_rust_permissions::Permission::new("crm.contacts.view", "View contacts");
# pub const DELETE_CONTACTS: laravel_rust_permissions::Permission = laravel_rust_permissions::Permission::new("crm.contacts.delete", "Delete contacts");
# use laravel_rust_permissions::HasPermissions;
# async fn example(user: User) -> laravel::Result<()> {
user.has_permission(&VIEW_CONTACTS).await?;
user.has_any_permission(&[VIEW_CONTACTS, DELETE_CONTACTS]).await?;
user.has_all_permissions(&[VIEW_CONTACTS, DELETE_CONTACTS]).await?;
user.permissions().await?;  // alles, was er hat, nach Namen sortiert
# Ok(())
# }
# fn main() {}
```

Als Middleware: `RequirePermission::<User>::new(..)`, `::any([..])` und `::all([..])`. Ein Gast wird zur Anmeldung geschickt wie auf jeder Route hinter `auth`, wer das Recht nicht hat, bekommt 403. Ohne ein einziges Recht gebaut (`any([])`, `all([])`) lässt sie niemanden durch und antwortet mit einem Serverfehler.

Ein Recht ist auch eine Ability des Frameworks, seine eigenen Prüfungen nehmen es also wie eine Policy-Methode:

```rust,no_run
# #[laravel::model::model]
# #[derive(laravel::auth::Authenticatable)]
# pub struct User {
#     pub id: i64,
#     #[auth(username)]
#     pub name: String,
#     #[serde(skip)]
#     pub password: laravel::hash::PasswordHash,
#     #[serde(skip)]
#     pub remember_token: Option<laravel::auth::RememberToken>,
#     #[default]
#     pub is_super_admin: bool,
# }
# impl laravel_rust_permissions::HasPermissions for User {
#     fn permission_holder_id(&self) -> i64 { self.id }
# }
# pub const VIEW_CONTACTS: laravel_rust_permissions::Permission = laravel_rust_permissions::Permission::new("crm.contacts.view", "View contacts");
# use laravel::prelude::*;
# async fn example(request: laravel::http::Request, user: User) -> laravel::Result<()> {
request.authorize::<User, _, _>(VIEW_CONTACTS, ()).await?;  // 403 für einen Gast oder ohne das Recht
request.can::<User, _, _>(VIEW_CONTACTS, ()).await?;
user.can(VIEW_CONTACTS, ()).await?;
# Ok(())
# }
# fn main() {}
```

Warum `RequirePermission` abgelehnt hat, steht auf `DEBUG` unter dem Ziel `laravel_rust_permissions` im Log: der Schlüssel des Inhabers, die Rechte, die die Route verlangt, und ob sie alle braucht. Ein Log-Level ab `info`, wie im Betrieb, lässt es weg.

## Vergeben und wegnehmen

```rust,no_run
# #[laravel::model::model]
# #[derive(laravel::auth::Authenticatable)]
# pub struct User {
#     pub id: i64,
#     #[auth(username)]
#     pub name: String,
#     #[serde(skip)]
#     pub password: laravel::hash::PasswordHash,
#     #[serde(skip)]
#     pub remember_token: Option<laravel::auth::RememberToken>,
#     #[default]
#     pub is_super_admin: bool,
# }
# impl laravel_rust_permissions::HasPermissions for User {
#     fn permission_holder_id(&self) -> i64 { self.id }
# }
# pub const VIEW_CONTACTS: laravel_rust_permissions::Permission = laravel_rust_permissions::Permission::new("crm.contacts.view", "View contacts");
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

Diese Methoden ändern, was man ihnen sagt. Wo ein Mensch entscheidet, prüfe vorher, ob er darf: `ensure_may_grant` lehnt ein Recht ab, das er nicht hat, `may_change` sagt, ob er ein Konto überhaupt ändern darf, und `held_beyond`, was im Weg steht. Die Routen des Pakets tun das schon.

Die Rechte einer [abgeschalteten](#2-provider-registrieren) Gruppe zählen hier mit, auf beiden Seiten: Sie gewähren gerade nichts, aber wieder, sobald die Gruppe an ist. Nur wer eines hat, über eine Rolle oder direkt, vergibt also eine Rolle, die es gespeichert hat, löscht eine solche Rolle oder ändert jemanden, der es hat. Die Formulare zeigen sie angehakt und gesperrt unter „Abgeschaltet“.

Prüfe und vergib in einer Transaktion, die Prüfung zuerst. `ensure_may_grant` hält die Rollen, die es bekommt, bis diese Transaktion endet, wer auch immer sie vergibt. So ändert oder löscht niemand eine davon zwischen Prüfung und Vergabe; eine Rolle, die seit dem Laden gelöscht wurde, scheitert mit `UNKNOWN_ROLE` an `roles`, wie bei `sync_roles`. Außerhalb der Transaktion liest die Prüfung einen Stand, den die Rolle bis zur Vergabe schon verlassen haben kann:

```rust,no_run
# #[laravel::model::model]
# #[derive(laravel::auth::Authenticatable)]
# pub struct User {
#     pub id: i64,
#     #[auth(username)]
#     pub name: String,
#     #[serde(skip)]
#     pub password: laravel::hash::PasswordHash,
#     #[serde(skip)]
#     pub remember_token: Option<laravel::auth::RememberToken>,
#     #[default]
#     pub is_super_admin: bool,
# }
# impl laravel_rust_permissions::HasPermissions for User {
#     fn permission_holder_id(&self) -> i64 { self.id }
# }
# use laravel::db;
# use laravel_rust_permissions::{HasPermissions, Permission, Role, ensure_may_grant_to};
# async fn example(me: User, user: User, roles: Vec<Role>, permissions: Vec<Permission>) -> laravel::Result<()> {
db::transaction(async |_| {
    ensure_may_grant_to(&me, &user, &roles, &permissions).await?;
    user.sync_roles(&roles).await?;
    user.sync_permissions(&permissions).await
})
.await?;
# Ok(())
# }
# fn main() {}
```

## Ereignisse

Jede Änderung einer Rolle oder dessen, was jemand hält, meldet ein Ereignis aus `laravel_rust_permissions::events`, in
der Transaktion, die sie macht, und nur, wenn sich etwas geändert hat: `RoleCreated`, `RoleUpdated` und `RoleDeleted`
mit Name und Rechten der Rolle vorher und nachher, `RolesChanged` und `DirectPermissionsChanged` mit der Art des
Inhabers (seinen `HolderTables`), seinem Schlüssel und dem, was er vorher und nachher hielt. Sie kommen von den Seiten
und Konsolenbefehlen des Pakets wie von den Methoden oben. Höre mit `#[listener(at_dispatch)]` darauf, um in derselben
Transaktion zu handeln, etwa um einen Eintrag ins Änderungsprotokoll zu schreiben, der mit der Änderung bleibt oder
geht:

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

Wer die Änderung gemacht hat, sagt ein Ereignis nicht: Der Listener läuft in der Anfrage, dem Befehl oder dem Job, der
sie machte, und liest es von dort.

## Die Routen

| Methode | Pfad | Mit `ui` | Als JSON |
| --- | --- | --- | --- |
| GET | `/roles` | die Liste | die Rollen, mit der Zahl ihrer Rechte |
| GET | `/roles/create` | das Formular | – |
| POST | `/roles` | zurück zur Liste | 201 mit der Rolle |
| GET | `/roles/{role}` | – | die Rolle mit ihren Rechten |
| GET | `/roles/{role}/edit` | das Formular | – |
| PUT | `/roles/{role}` | zurück zur Liste | die Rolle |
| DELETE | `/roles/{role}` | zurück zur Liste | 204 |

`POST` und `PUT` nehmen eine ganze Rolle: `name` und `permissions`, die Namen der Rechte, die sie gewährt, `[]` für keine. `PATCH` nimmt `name` und, wenn sie sich ändern, `permissions`: Eine Rolle, deren `permissions` es weglässt, behält sie. Fehlt `permissions` bei `POST` oder `PUT`, oder ist es irgendwo `null`, scheitert die Anfrage mit `PERMISSIONS_AS_LIST`. Das Formular des Pakets schickt `[]`, wenn kein Kästchen angekreuzt ist, denn ein Browser schickt kein leeres Kästchen.

Ein Client, der JSON verlangt (`Accept: application/json`), bekommt immer JSON. Fehler kommen als 422 mit den Meldungen je Feld: `GRANT_EXCEEDS_OWN`, `TAKING_EXCEEDS_OWN`, `KEPT_FOR_SELF`, `NAME_TAKEN`, `SYSTEM_ROLE_LOCKED`, `UNDECLARED`, `INVISIBLE_CHARACTERS` und `PASSWORD_REQUIRED`, dazu deine eigenen auf `current_password`. `MESSAGES` führt sie mit je einem Namen, etwa `permissions_name_taken`: Gib die Liste deinen Übersetzungen und übersetze sie unter `validation.<name>`. So geht keine Übersetzung verloren, wenn ein Update den Wortlaut ändert.

## Konsole

| Befehl | Was er tut |
| --- | --- |
| `laravel permissions:roles` | Listet die Rollen. |
| `laravel permissions:create-role <name> [rechte…]` | Legt eine Rolle an. |
| `laravel permissions:delete-role <name>` | Löscht eine Rolle. |
| `laravel permissions:assign-role <benutzer> <rolle>` | Gibt einem Benutzer eine Rolle. |
| `laravel permissions:remove-role <benutzer> <rolle>` | Nimmt einem Benutzer eine Rolle. |
| `laravel permissions:show <benutzer>` | Zeigt Rollen und Rechte eines Benutzers. |
| `laravel permissions:ui` | Schreibt die Seiten nach `resources/js` (mit `ui`). |

Die Konsole handelt als Betreiber, der alles vergeben darf. So richtest du den ersten Administrator ein.

## Ohne Inertia

Lass das Feature `ui` aus: Dieselben Routen antworten mit JSON für einen eigenen Client (siehe [Die Routen](#die-routen)), und die Rust-Funktionen des Kerns tragen eigene Seiten. Zwei Handler mit einfachen HTML-Views, `resources/views/roles/index.html`:

```rust,no_run
# #[laravel::model::model]
# #[derive(laravel::auth::Authenticatable)]
# pub struct User {
#     pub id: i64,
#     #[auth(username)]
#     pub name: String,
#     #[serde(skip)]
#     pub password: laravel::hash::PasswordHash,
#     #[serde(skip)]
#     pub remember_token: Option<laravel::auth::RememberToken>,
#     #[default]
#     pub is_super_admin: bool,
# }
# impl laravel_rust_permissions::HasPermissions for User {
#     fn permission_holder_id(&self) -> i64 { self.id }
# }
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
    // Als wer angemeldet ist: ein Recht, das er nicht hat, wird ein Fehler am Feld.
    Role::create_as(&me, input).await?;

    Ok(Redirect::to("/team/roles"))
}
# fn main() {}
```

`update_as` und `delete_as` ändern und löschen eine Rolle genauso, und `user.sync_roles(..)` vergibt Rollen, nachdem `may_change` gesagt hat, dass die Person darf, und `ensure_may_grant_to` geprüft hat, was sie vergibt, in einer Transaktion wie oben. Bevor du die Rechte einer vergebenen Rolle änderst oder sie löschst, prüfe das Passwort wie die Routen des Pakets, und frage in der Transaktion, die die Rolle ändert, nachdem du ihre Zeile gesperrt hast (`db::table("roles").filter(col("id").eq(role.id)).lock_for_update()`), ob jemand sie hat. So zählt auch, wem die Rolle in diesem Moment gegeben wird. Findet die Sperre keine Zeile, wurde die Rolle in der Zwischenzeit gelöscht: Brich dort ab, wie die Routen mit `404`. Die Routen lesen es aus eigenen Bodys, `roles::RoleForm` für `PUT` und `roles::RoleDeletion` für `DELETE`; `RoleInput` bleibt die Rolle allein.

## TypeScript

Mit dem Feature `typescript` implementieren die Typen, die eine Seite zeigt, das `TS` von [ts-rs](https://crates.io/crates/ts-rs): `Access`, `PermissionGroup`, `Permission`, `Role`, `roles::RoleSort` und `roles::RoleDirection`. Ein Seiten-Struct von [laravel-rust-wayfinder](https://crates.io/crates/laravel-rust-wayfinder) kann sie dann enthalten, und `wayfinder:generate` schreibt ihr TypeScript neben das der Seite:

```rust,no_run
use laravel_rust_permissions::Access;
use laravel_rust_wayfinder::Page;

#[derive(Page)]
#[page("users/Form")]
struct Form {
    access: Access,
    action: String,
}
# fn main() {}
```

In TypeScript heißt `Access` `UserAccess` und die Rolle, die es anbietet, `AccessRole`, damit sie nicht mit gleichnamigen Typen anderswo zusammenstoßen, etwa dem Zugriff eines MCP-Tokens; die anderen behalten ihren Rust-Namen:

| Rust | TypeScript |
| --- | --- |
| `Access` | `UserAccess` |
| die Rolle, die `Access` anbietet | `AccessRole` |
| `Permission`, `PermissionGroup`, `Role` | `Permission`, `PermissionGroup`, `Role` |
| `roles::RoleSort`, `roles::RoleDirection` | `RoleSort`, `RoleDirection` |

Mit `ui` kommen für die Liste der Rollen `PermissionsRoleRow` und `PermissionsRoleQuery` dazu, und `wayfinder:generate` typt die Seiten `vendor/permissions/roles/Index` und `vendor/permissions/roles/Form`.

Zeitstempel sind `string`, wie serde sie schickt.

Mit eingeschaltetem Feature gehört ts-rs zur öffentlichen API: Eine neue Hauptversion von ts-rs kommt mit einer neuen Minor-Version dieser Crate. Ohne das Feature wird nichts davon gebaut.

## Aktualisieren

Nach `cargo update` mit `ui` `laravel permissions:ui` ausführen, damit die Seiten in `resources/js` zur neuen Version passen; `assert_ui_current` scheitert, bis das geschehen ist.

Ab 0.2.2 bleiben zwei Rollen mit verwechselbaren Namen, die vorher gespeichert wurden, beide bestehen, aber keine lässt sich mehr unter ihrem Namen speichern: Das Speichern scheitert mit `NAME_TAKEN`, auch wenn sich nur ihre Rechte ändern. Benenne eine der beiden um, dann speichern beide wieder.

### Von 0.6 auf 0.7

Hebe die Version auf `0.7`. Mit `ui`: `laravel permissions:ui` ausführen, danach `laravel wayfinder:generate`. Dann:

1. Ein `match` auf `roles::RoleSort` braucht einen Zweig `_`: Das Enum ist jetzt `#[non_exhaustive]`, damit eine neue Sortierung nichts bricht.
2. `MenuItem` ist `laravel_rust_support::MenuItem`, hier weiter re-exportiert, mit denselben Feldern. Ein Struct-Literal geht nicht mehr; nimm `MenuItem::new(label, href, flag)`.
3. `GET /roles/{role}` schickt einen Browser zum Formular der Rolle; ein Client, der JSON verlangt, bekommt weiter die Rolle.

### Von 0.6.0 auf 0.6.1

Vergeben und Wegnehmen zählen die gespeicherten Rechte abgeschalteter Gruppen mit: Wer eine Rolle mit einem solchen Recht vergab oder löschte, ohne es selbst zu haben, wird jetzt abgewiesen. Mit `ui`: `laravel permissions:ui` ausführen, danach `laravel wayfinder:generate`, denn das Rollenformular und `UserAccess` zeigen diese Rechte.

### Von 0.5 auf 0.6

Die Props der Seiten typt jetzt das Paket, als Rust-Structs, die `wayfinder:generate` als TypeScript schreibt, und die Seiten lesen sie aus `@/wayfinder/pages`. Ohne `ui` ändert sich nur die Version.

1. Hebe die Version auf `0.6`.
2. Mit `ui`: Nimm `laravel-rust-wayfinder` 0.3.2 oder neuer auf und melde seinen `WayfinderServiceProvider` an, falls die Anwendung ihn noch nicht hat.
3. Führe `laravel permissions:ui` aus, danach `laravel wayfinder:generate`. Der Befehl entfernt `resources/js/vendor/permissions/types.ts`: Eigener Code, der `Permission` oder `PermissionGroup` von dort importiert hat, importiert sie aus `@/wayfinder/pages`.

### Von 0.4 auf 0.5

Zuerst die Anwendung auf laravel-rust 0.3 heben, wie dessen `docs/upgrade.md` es beschreibt, und diese Abhängigkeit im selben Schritt auf `0.5`. Sonst ändert sich nichts.

### Von 0.3 auf 0.4

Hebe die Version auf `0.4`. Die Rollen-Routen bringen ihre Prüfung jetzt mit und müssen wissen, wer sie nutzen darf:

1. Setze `RoleManager` für deinen Benutzertyp um, mit der Antwort, die bisher deine Prüfung gab:

   ```rust,no_run
   # #[laravel::model::model]
   # #[derive(laravel::auth::Authenticatable)]
   # pub struct User {
   #     pub id: i64,
   #     #[auth(username)]
   #     pub name: String,
   #     #[serde(skip)]
   #     pub password: laravel::hash::PasswordHash,
   #     #[serde(skip)]
   #     pub remember_token: Option<laravel::auth::RememberToken>,
   #     #[default]
   #     pub is_super_admin: bool,
   # }
   # impl laravel_rust_permissions::HasPermissions for User {
   #     fn permission_holder_id(&self) -> i64 { self.id }
   # }
   # pub const MANAGE_ROLES: laravel_rust_permissions::Permission = laravel_rust_permissions::Permission::new("admin.roles.manage", "Manage roles");
   # use laravel_rust_permissions::{HasPermissions, RoleManager};
   impl RoleManager for User {
       async fn may_manage_roles(&self) -> laravel::Result<bool> {
           self.has_permission(&MANAGE_ROLES).await
       }
   }
   # fn main() {}
   ```

2. Hänge `routes::<User>` ein und lass deine Prüfung weg: `route.prefix("/admin").group(laravel_rust_permissions::routes::<User>)`.
3. Wer angemeldet ist, aber keine Rollen verwalten darf, bekommt dort `404` statt der `403` von `RequirePermission`.

### Von 0.2 auf 0.3

`cargo update` bleibt bei 0.2, die Version hebst du selbst auf `0.3`. Danach zeigt der Compiler jede Stelle, die sich ändert:

1. Der Provider nimmt deinen Benutzertyp, `keep_for_self` nicht mehr: `PermissionsServiceProvider::new::<User>(catalog).keep_for_self([MANAGE_ROLES])`. Ohne Rechte, die jemand für sich behält, lässt du `keep_for_self` weg.
2. `PermissionGroup` entsteht mit `PermissionGroup::new(label, &[..])`; die Felder von `Permission` und `PermissionGroup` liest du mit `name()`, `label()` und `permissions()`.
3. `permissions()` und `direct_permissions()` von `HasPermissions` geben ein `BTreeSet<Permission>` zurück, `Role::permissions()` einen `Vec<Permission>`, jeweils nach Namen sortiert und nur mit Rechten, die der Katalog deklariert. Wo du Namen brauchst, etwa in JSON: `.iter().map(Permission::name)`. `Role::permissions()` einer Systemrolle ist der ganze Katalog.
4. `RoleInput::permissions` ist ein `Vec<String>`: `RoleInput { name, permissions: vec![..] }` statt `Some(vec![..])`. Eine Anfrage muss es schicken: Fehlt es oder ist es `null`, scheitert sie mit `PERMISSIONS_AS_LIST`; 0.2 nahm beides als „keine“. Für eine Änderung, die behält, was sie weglässt, etwa ein Werkzeug, das nur umbenennt, nimm `RoleChanges` mit `Role::change_as`.
5. Ein Recht, das im Katalog doppelt deklariert ist, hält die Anwendung beim Start an; gib jedem einen eigenen Namen.
6. Die Rollen-Routen: `PUT` braucht `permissions`, `[]` für keine; `PATCH` behält sie, wenn es sie weglässt; `null` scheitert überall. Ein Client, der `{ "name": … }` schickte, um eine Rolle zu leeren, schickt jetzt `"permissions": []`. Führe `laravel permissions:ui` aus, damit das Formular des Pakets `[]` schickt, wenn kein Kästchen angekreuzt ist: Ein Inertia-Formular schickt JSON, und das kann eine leere Liste enthalten. Ein klassisches Formular (`application/x-www-form-urlencoded`) kann das nicht, deshalb bekommt sein `PUT` ohne angekreuztes Kästchen 422 statt einer Rolle ohne Rechte; schicke solche Formulare als JSON, oder mit `PATCH`, um die Rechte zu behalten.
7. Übersetze `PERMISSIONS_AS_LIST` und `UNKNOWN_ROLE`, in `MESSAGES` als `permissions_permissions_as_list` und `permissions_unknown_role`.

Was eine Rolle gewährt und was jemand hat, lässt jetzt Rechte aus, die kein Modul mehr deklariert: Sie gewähren nichts und halten niemanden, der sie nicht hat, mehr davon ab, eine Rolle zu speichern, die noch eines davon trägt. Beim nächsten Speichern einer solchen Rolle verschwinden sie aus der Datenbank; die einer Gruppe, die der Katalog [abgeschaltet](#2-provider-registrieren) hat, bleiben ab 0.5.1. Deshalb antwortet `has_permission` für ein Recht, das der Katalog nicht deklariert, mit `false`, was auch immer gespeichert ist: Deklariere jedes Recht, das dein Code prüft.

### Von 0.1 auf 0.2

`cargo update` bleibt bei 0.1, die Version hebst du selbst:

1. In `Cargo.toml`: `laravel-rust-permissions = { version = "0.2", … }`.
2. Eine Passwortprüfung anmelden: `.confirm_passwords_with(..)` mit einer eigenen `PasswordConfirmation` (siehe [Provider registrieren](#2-provider-registrieren)). Ohne sie scheitert das Ändern einer vergebenen Rolle mit einem Serverfehler.
3. Weitere Inhaber-Arten nennen, falls du welche hast: `.other_holders([..])`.
4. `PASSWORD_REQUIRED` übersetzen: In `MESSAGES` heißt es `permissions_password_required`.
5. Mit `ui` `laravel permissions:ui` ausführen.

Sonst ändert sich für deinen eigenen Code nichts: `RoleInput` und die Funktionen wie `Role::update_as` bleiben, wie sie waren. Ändern muss sich nur eine eigene Route, die die Handler des Pakets einzeln einhängt: `roles::update` bekommt den Body jetzt als `ValidRequest<RoleForm>`, die Felder von `RoleInput` und `current_password`, und `roles::destroy` als `ValidRequest<RoleDeletion>`.

## Grenzen

- **Ein Guard.** Rollen gehören der Anwendung, nicht einem Guard oder einem Team.
- **Keine Platzhalter.** `crm.*` ist ein Name wie jeder andere, kein Muster.
- **Verwechselbare Namen, gleichzeitig gespeichert, außerhalb von PostgreSQL.** Der Name einer Rolle darf nicht wie der einer anderen aussehen (die Skeletons aus [Unicode Technical Standard #39](https://www.unicode.org/reports/tr39/#Confusable_Detection), mit Leerzeichen, wie eine Seite sie zeigt): „Аdmin“ mit kyrillischem „А“ ist vergeben, wenn es „Admin“ gibt. Der Standard hält auch „Kem“ für „Kern“ („rn“ sieht aus wie „m“); so ein Paar braucht einen anderen Namen. Unter PostgreSQL warten Anlegen und Umbenennen unter einer Advisory-Sperre aufeinander, so kommen auch zwei gleichzeitig gespeicherte Rollen nicht daran vorbei; das ist getestet. SQLite schreibt nur eine Transaktion zur Zeit, und das zweite Speichern kann dort mit einem Datenbankfehler statt `NAME_TAKEN` scheitern. Unter MySQL und MariaDB nimmt das Paket keine Sperre, dort können zwei gleichzeitig gespeicherte Rollen beide durchkommen.

## Entwickeln

```sh
cargo clippy --all-targets --all-features --locked -- -D warnings
cargo test --all-features --locked             # gegen die Datenbank unter DATABASE_URL: postgres://, mysql://, mariadb:// oder sqlite://
cargo test --no-default-features --locked      # nur der Kern
PERMISSIONS_BLESS=1 cargo test --all-features --test typescript --test roles   # die TypeScript-Fixture und die Typen der Seiten nach einer gewollten Änderung neu schreiben
cargo deny check
scripts/rust-like-ci.sh                        # die Rust-Jobs der CI mit deren Rust-Versionen, in Docker, mit eigenem PostgreSQL, MySQL, MariaDB und SQLite
npm ci && npm run types:check && npm run check && npm test   # die Seiten, gegen Platzhalter für shadcn/ui
```

## Starter-Kit

[laravel-rust-react-starter-kit](https://github.com/bastianhenneberg/laravel-rust-react-starter-kit) ist eine Laravel-for-Rust-Anwendung mit React und Inertia, in der dieses Paket schon eingebaut ist: Seiten für Rollen und Rechte, Administrator als Systemrolle und die Prüfungen in Handlern und MCP-Werkzeugen. Leg damit eine neue App an (Use this template auf GitHub), um das Paket in Aktion zu sehen oder gleich damit anzufangen.

## Lizenz

MIT. Siehe `LICENSE`.
