#![cfg(feature = "ui")]

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::{DELETE_CONTACTS, MANAGE_ROLES, User, VIEW_CONTACTS};
use laravel::db::{self, col};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel_rust_permissions::{
    GRANT_EXCEEDS_OWN, HasPermissions, KEPT_FOR_SELF, KeptForSelf, NAME_TAKEN, PERMISSIONS_AS_LIST, Permission, Role,
    TAKING_EXCEEDS_OWN, UNDECLARED, assert_ui_current,
};

/// How the package's page sends its form: an Inertia visit, with the fields as JSON.
const PAGE: (&str, &str) = ("accept", "text/html, application/xhtml+xml");
const INERTIA: (&str, &str) = ("x-inertia", "true");

/// The test application where the pages are, so the types are generated for them.
fn in_the_crates_directory() -> Application {
    common::configure()
        .with_env("APP_BASE_PATH", env!("CARGO_MANIFEST_DIR"))
        .create()
}

/// The TypeScript the pages read their props from, as `wayfinder:generate` writes it into an application: checked in
/// at `resources/js/wayfinder`, so the pages are type-checked here. `PERMISSIONS_BLESS=1` writes it anew.
#[laravel::test(app = in_the_crates_directory)]
async fn the_types_of_the_pages_are_current(app: Application) -> laravel::Result<()> {
    let command = if std::env::var_os("PERMISSIONS_BLESS").is_some() {
        "wayfinder:generate"
    } else {
        "wayfinder:generate --check"
    };

    app.command(command).await.assert_successful();

    Ok(())
}

async fn manager() -> laravel::Result<User> {
    let user = User::named("Ada").await?;
    user.give_permission(&MANAGE_ROLES).await?;

    Ok(user)
}

#[laravel::test(app = common::create)]
async fn the_list_shows_every_role_with_its_permission_count(app: Application) -> laravel::Result<()> {
    let sales = create!(Role { name: "Sales" }).await?;
    sales.sync_permissions(&[VIEW_CONTACTS, DELETE_CONTACTS]).await?;
    create!(Role { name: "Accounting" }).await?;

    app.get("/admin/roles")
        .acting_as(&manager().await?)
        .await
        .assert_inertia()
        .component("vendor/permissions/roles/Index")
        .has_count("roles", 2)
        .first("roles", |role| {
            role.equals("name", "Accounting").equals("permissions", 0).etc()
        })
        .equals("roles.1.name", "Sales")
        .equals("roles.1.permissions", 2)
        .satisfies("roles.1.href", |href: String| {
            href.ends_with(&format!("/admin/roles/{}/edit", sales.id))
        });

    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_list_is_sorted_by_name_or_permission_count_as_the_url_says(app: Application) -> laravel::Result<()> {
    let sales = create!(Role { name: "Sales" }).await?;
    sales.sync_permissions(&[VIEW_CONTACTS, DELETE_CONTACTS]).await?;
    let support = create!(Role { name: "Support" }).await?;
    support.sync_permissions(&[VIEW_CONTACTS]).await?;
    create!(Role { name: "Accounting" }).await?;
    create!(Role { name: "Billing" }).await?;
    let ada = manager().await?;

    for (query, sort, direction, names) in [
        ("", "name", "asc", ["Accounting", "Billing", "Sales", "Support"]),
        (
            "?direction=desc",
            "name",
            "desc",
            ["Support", "Sales", "Billing", "Accounting"],
        ),
        (
            "?sort=permissions",
            "permissions",
            "asc",
            ["Accounting", "Billing", "Support", "Sales"],
        ),
        (
            "?sort=permissions&direction=desc",
            "permissions",
            "desc",
            ["Sales", "Support", "Accounting", "Billing"],
        ),
        (
            "?sort=created_at&direction=up",
            "name",
            "asc",
            ["Accounting", "Billing", "Sales", "Support"],
        ),
    ] {
        let page = app.get(format!("/admin/roles{query}")).acting_as(&ada).await;
        let inertia = page.assert_inertia();
        let mut listed = inertia.equals("query.sort", sort).equals("query.direction", direction);
        for (position, name) in names.iter().enumerate() {
            listed = listed.equals(&format!("roles.{position}.name"), *name);
        }
    }

    Ok(())
}

#[laravel::test(app = common::create)]
async fn only_users_who_may_manage_roles_get_in(app: Application) -> laravel::Result<()> {
    app.get("/admin/roles").await.assert_unauthorized();

    app.get("/admin/roles")
        .acting_as(&User::named("Bob").await?)
        .await
        .assert_not_found();

    Ok(())
}

/// The right comes before the input: someone who may not manage roles learns nothing from what the form refuses.
#[laravel::test(app = common::create)]
async fn a_new_role_with_invalid_input_is_turned_away_before_its_input_is_read(
    app: Application,
) -> laravel::Result<()> {
    let invalid = [("name", "Service"), ("permissions[]", "crm.contacts.export")];

    app.post("/admin/roles").form(invalid).await.assert_unauthorized();
    app.post("/admin/roles")
        .acting_as(&User::named("Bob").await?)
        .form(invalid)
        .await
        .assert_not_found();
    app.post("/admin/roles")
        .acting_as(&manager().await?)
        .form(invalid)
        .await
        .assert_invalid_messages(&[("permissions", UNDECLARED)]);

    assert_eq!(Role::query().count().await?, 0);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_form_shows_the_declared_permissions_by_group(app: Application) -> laravel::Result<()> {
    let sales = create!(Role { name: "Sales" }).await?;
    sales.grant(&VIEW_CONTACTS).await?;

    app.get(format!("/admin/roles/{}/edit", sales.id))
        .acting_as(&manager().await?)
        .await
        .assert_inertia()
        .component("vendor/permissions/roles/Form")
        .equals("role.name", "Sales")
        .satisfies("action", |action: String| {
            action.ends_with(&format!("/admin/roles/{}", sales.id))
        })
        .equals("granted", json!(["crm.contacts.view"]))
        .has_count("groups", 2)
        .equals("groups.0.label", "CRM")
        .equals("groups.0.permissions.1.name", "crm.contacts.delete")
        .equals("held", false);

    // Once people hold it, changing it asks for the password.
    User::named("Bob").await?.assign_role(&sales).await?;
    app.get(format!("/admin/roles/{}/edit", sales.id))
        .acting_as(&manager().await?)
        .await
        .assert_inertia()
        .equals("held", true);

    Ok(())
}

// A browser that opens a role's address gets its form, not the role as JSON.
#[laravel::test(app = common::create)]
async fn a_browser_opening_a_role_goes_to_its_form(app: Application) -> laravel::Result<()> {
    let sales = create!(Role { name: "Sales" }).await?;

    app.get(format!("/admin/roles/{}", sales.id))
        .acting_as(&manager().await?)
        .await
        .assert_redirect_to(format!("/admin/roles/{}/edit", sales.id));
    app.get(format!("/admin/roles/{}", sales.id))
        .acting_as(&User::named("Bob").await?)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_role_is_created_with_its_permissions(app: Application) -> laravel::Result<()> {
    let ada = manager().await?;
    // What a role grants, its creator holds.
    ada.give_permission(&VIEW_CONTACTS).await?;
    ada.give_permission(&DELETE_CONTACTS).await?;
    app.post("/admin/roles")
        .acting_as(&ada)
        .form([
            ("name", "Sales"),
            ("permissions[]", "crm.contacts.view"),
            ("permissions[]", "crm.contacts.delete"),
        ])
        .follow_redirects()
        .await
        .assert_inertia()
        .component("vendor/permissions/roles/Index")
        .flash(
            "toast",
            json!({ "type": "success", "message": "permissions.roles.created" }),
        );

    let sales = Role::query().filter(Role::name.eq("Sales")).first_or_fail().await?;

    assert_eq!(
        Vec::from_iter(sales.permissions().await?),
        [DELETE_CONTACTS, VIEW_CONTACTS]
    );

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_role_is_renamed_and_its_permissions_replaced(app: Application) -> laravel::Result<()> {
    let sales = create!(Role { name: "Sales" }).await?;
    sales.sync_permissions(&[VIEW_CONTACTS, DELETE_CONTACTS]).await?;
    let manager = manager().await?;
    manager.give_permission(&DELETE_CONTACTS).await?;

    app.put(format!("/admin/roles/{}", sales.id))
        .acting_as(&manager)
        .form([("name", "Field sales"), ("permissions[]", "crm.contacts.view")])
        .follow_redirects()
        .await
        .assert_inertia()
        .component("vendor/permissions/roles/Index")
        .flash(
            "toast",
            json!({ "type": "success", "message": "permissions.roles.saved" }),
        );

    let sales = Role::find_or_fail(sales.id).await?;

    assert_eq!(sales.name, "Field sales");
    assert_eq!(Vec::from_iter(sales.permissions().await?), [VIEW_CONTACTS]);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_role_keeps_its_name_and_unticking_everything_clears_it(app: Application) -> laravel::Result<()> {
    let sales = create!(Role { name: "Sales" }).await?;
    sales.grant(&VIEW_CONTACTS).await?;
    let manager = manager().await?;
    manager.give_permission(&VIEW_CONTACTS).await?;

    app.put(format!("/admin/roles/{}", sales.id))
        .acting_as(&manager)
        .json(json!({ "name": "Sales", "permissions": [] }))
        .header(PAGE.0, PAGE.1)
        .header(INERTIA.0, INERTIA.1)
        .await
        .assert_redirect_to("/admin/roles");

    assert_eq!(
        Vec::from_iter(Role::find_or_fail(sales.id).await?.permissions().await?),
        Vec::<Permission>::new()
    );

    Ok(())
}

/// Two people have the form open: what one changed isn't undone by the other, who saw the role before.
#[laravel::test(app = common::create)]
async fn a_form_opened_earlier_changes_only_what_its_sender_changed(app: Application) -> laravel::Result<()> {
    let manager = manager().await?;
    manager.give_permission(&VIEW_CONTACTS).await?;
    manager.give_permission(&DELETE_CONTACTS).await?;
    let sales = create!(Role { name: "Sales" }).await?;
    let path = format!("/admin/roles/{}", sales.id);
    let save = async |body| {
        app.patch(&path)
            .acting_as(&manager)
            .json(body)
            .header(PAGE.0, PAGE.1)
            .header(INERTIA.0, INERTIA.1)
            .await
            .assert_redirect_to("/admin/roles");
        let role = Role::find_or_fail(sales.id).await?;
        let granted = Vec::from_iter(role.permissions().await?);
        Ok::<_, laravel::Error>((role.name, granted))
    };

    // The form showed "Sales" with viewing; meanwhile viewing was taken away and the role renamed.
    let mut renamed = Role::find_or_fail(sales.id).await?;
    update!(renamed { name: "Field sales" }).await?;
    let adds_deleting = json!({
        "name": "Sales",
        "name_seen": "Sales",
        "permissions": ["crm.contacts.view", "crm.contacts.delete"],
        "permissions_seen": ["crm.contacts.view"],
    });
    assert_eq!(
        save(adds_deleting).await?,
        ("Field sales".to_owned(), vec![DELETE_CONTACTS])
    );

    // It showed nothing granted; meanwhile deleting was given.
    let adds_viewing = json!({
        "name": "Support",
        "name_seen": "Sales",
        "permissions": ["crm.contacts.view"],
        "permissions_seen": [],
    });
    assert_eq!(
        save(adds_viewing).await?,
        ("Support".to_owned(), vec![DELETE_CONTACTS, VIEW_CONTACTS])
    );

    // It showed both and takes one away, which stays away; without what it showed, the list replaces all.
    let takes_viewing = json!({
        "name": "Support",
        "permissions": ["crm.contacts.delete"],
        "permissions_seen": ["crm.contacts.delete", "crm.contacts.view"],
    });
    assert_eq!(save(takes_viewing).await?.1, [DELETE_CONTACTS]);
    let replaces = json!({ "name": "Support", "permissions": ["crm.contacts.view"] });
    assert_eq!(save(replaces).await?.1, [VIEW_CONTACTS]);

    app.patch(&path)
        .acting_as(&manager)
        .json(json!({ "name": "Support", "permissions": [], "permissions_seen": null }))
        .await
        .assert_invalid(&["permissions_seen"]);

    Ok(())
}

/// A classic form can't send an empty list: its `PUT` without a ticked box is refused, not taken for "none".
#[laravel::test(app = common::create)]
async fn a_form_that_sends_no_permissions_is_refused(app: Application) -> laravel::Result<()> {
    let sales = create!(Role { name: "Sales" }).await?;
    sales.grant(&VIEW_CONTACTS).await?;
    let manager = manager().await?;
    manager.give_permission(&VIEW_CONTACTS).await?;

    app.put(format!("/admin/roles/{}", sales.id))
        .acting_as(&manager)
        .form([("name", "Sales")])
        .await
        .assert_invalid_messages(&[("permissions", PERMISSIONS_AS_LIST)]);

    assert_eq!(
        Vec::from_iter(Role::find_or_fail(sales.id).await?.permissions().await?),
        [VIEW_CONTACTS]
    );

    Ok(())
}

#[laravel::test(app = common::create)]
async fn names_must_be_unique_and_permissions_declared(app: Application) -> laravel::Result<()> {
    create!(Role { name: "Sales" }).await?;
    let manager = manager().await?;

    let support = create!(Role { name: "Support" }).await?;

    app.post("/admin/roles")
        .acting_as(&manager)
        .json(json!({ "name": "Sales", "permissions": [] }))
        .header(PAGE.0, PAGE.1)
        .header(INERTIA.0, INERTIA.1)
        .await
        .assert_invalid_messages(&[("name", NAME_TAKEN)]);

    app.put(format!("/admin/roles/{}", support.id))
        .acting_as(&manager)
        .json(json!({ "name": "Sales", "permissions": [] }))
        .header(PAGE.0, PAGE.1)
        .header(INERTIA.0, INERTIA.1)
        .await
        .assert_invalid_messages(&[("name", NAME_TAKEN)]);

    for look_alike in ["Sales\u{2800}", "Sal\u{0435}s"] {
        app.post("/admin/roles")
            .acting_as(&manager)
            .json(json!({ "name": look_alike, "permissions": [] }))
            .header(PAGE.0, PAGE.1)
            .header(INERTIA.0, INERTIA.1)
            .await
            .assert_invalid_messages(&[("name", NAME_TAKEN)]);
    }

    app.post("/admin/roles")
        .acting_as(&manager)
        .form([("name", "Service"), ("permissions[]", "crm.contacts.export")])
        .await
        .assert_invalid_messages(&[("permissions", UNDECLARED)]);

    assert_eq!(Role::query().count().await?, 2);
    assert_eq!(Role::find_or_fail(support.id).await?.name, "Support");

    Ok(())
}

#[laravel::test(app = common::create)]
async fn deleting_a_role_takes_its_permissions_from_its_holders(app: Application) -> laravel::Result<()> {
    let sales = create!(Role { name: "Sales" }).await?;
    sales.grant(&VIEW_CONTACTS).await?;
    let bob = User::named("Bob").await?;
    bob.assign_role(&sales).await?;
    let manager = manager().await?;
    manager.give_permission(&VIEW_CONTACTS).await?;

    app.delete(format!("/admin/roles/{}", sales.id))
        .acting_as(&manager)
        .form([("current_password", "secret")])
        .follow_redirects()
        .await
        .assert_inertia()
        .component("vendor/permissions/roles/Index")
        .flash(
            "toast",
            json!({ "type": "success", "message": "permissions.roles.deleted" }),
        );

    app.assert_model_missing(&sales).await;
    assert!(!bob.has_permission(&VIEW_CONTACTS).await?);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn nobody_takes_a_kept_permission_from_themselves_through_a_role(app: Application) -> laravel::Result<()> {
    let admins = create!(Role { name: "Admins" }).await?;
    admins.sync_permissions(&[MANAGE_ROLES, VIEW_CONTACTS]).await?;
    let ada = User::named("Ada").await?;
    ada.assign_role(&admins).await?;

    app.put(format!("/admin/roles/{}", admins.id))
        .acting_as(&ada)
        .form([
            ("name", "Renamed"),
            ("permissions[]", "crm.contacts.view"),
            ("current_password", "secret"),
        ])
        .await
        .assert_invalid_messages(&[("permissions", KEPT_FOR_SELF)]);

    app.delete(format!("/admin/roles/{}", admins.id))
        .acting_as(&ada)
        .form([("current_password", "secret")])
        .await
        .assert_invalid_messages(&[("permissions", KEPT_FOR_SELF)]);

    // An undone change confirms nothing.
    app.delete(format!("/admin/roles/{}", admins.id))
        .acting_as(&ada)
        .from(&format!("/admin/roles/{}/edit", admins.id))
        .form([("current_password", "secret")])
        .follow_redirects()
        .await
        .assert_inertia()
        .component("vendor/permissions/roles/Form")
        .missing_flash("toast");

    // Both are undone whole, the name included.
    let admins = Role::find_or_fail(admins.id).await?;
    assert_eq!(admins.name, "Admins");
    assert_eq!(
        Vec::from_iter(admins.permissions().await?),
        [MANAGE_ROLES, VIEW_CONTACTS]
    );
    assert!(ada.has_permission(&MANAGE_ROLES).await?);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_kept_permission_held_another_way_or_by_a_super_admin_may_go(app: Application) -> laravel::Result<()> {
    let admins = create!(Role { name: "Admins" }).await?;
    admins.grant(&MANAGE_ROLES).await?;
    let ada = User::named("Ada").await?;
    ada.assign_role(&admins).await?;
    ada.give_permission(&MANAGE_ROLES).await?;

    app.put(format!("/admin/roles/{}", admins.id))
        .acting_as(&ada)
        .json(json!({ "name": "Admins", "permissions": [], "current_password": "secret" }))
        .header(PAGE.0, PAGE.1)
        .header(INERTIA.0, INERTIA.1)
        .await
        .assert_redirect_to("/admin/roles");

    assert_eq!(
        Vec::from_iter(Role::find_or_fail(admins.id).await?.permissions().await?),
        Vec::<Permission>::new()
    );

    let root = create!(User {
        name: "Root",
        password: "secret",
        is_super_admin: true
    })
    .await?;
    root.assign_role(&admins).await?;

    app.delete(format!("/admin/roles/{}", admins.id))
        .acting_as(&root)
        .form([("current_password", "secret")])
        .await
        .assert_redirect_to("/admin/roles");

    app.assert_model_missing(&admins).await;

    Ok(())
}

async fn administrator() -> laravel::Result<Role> {
    create!(Role {
        name: "Administrator",
        is_system: true
    })
    .await
}

#[laravel::test(app = common::create)]
async fn the_list_marks_a_system_role_and_counts_the_whole_catalog(app: Application) -> laravel::Result<()> {
    administrator().await?;
    create!(Role { name: "Sales" }).await?;

    app.get("/admin/roles")
        .acting_as(&manager().await?)
        .await
        .assert_inertia()
        .has_count("roles", 2)
        .first("roles", |role| {
            role.equals("name", "Administrator")
                .equals("is_system", true)
                .equals("permissions", 3)
                .etc()
        })
        .equals("roles.1.is_system", false)
        .equals("roles.1.permissions", 0);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_form_shows_a_system_role_with_every_permission(app: Application) -> laravel::Result<()> {
    let administrator = administrator().await?;
    User::named("Bob").await?.assign_role(&administrator).await?;

    app.get(format!("/admin/roles/{}/edit", administrator.id))
        .acting_as(&manager().await?)
        .await
        .assert_inertia()
        .component("vendor/permissions/roles/Form")
        .equals("role.is_system", true)
        .equals("held", false)
        .equals(
            "granted",
            json!(["admin.roles.manage", "crm.contacts.delete", "crm.contacts.view"]),
        );

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_system_role_is_neither_changed_nor_deleted(app: Application) -> laravel::Result<()> {
    let administrator = administrator().await?;
    let manager = manager().await?;
    let path = format!("/admin/roles/{}", administrator.id);

    app.put(&path)
        .acting_as(&manager)
        .form([("name", "Renamed"), ("permissions[]", "crm.contacts.view")])
        .follow_redirects()
        .await
        .assert_inertia()
        .component("vendor/permissions/roles/Index")
        .flash(
            "toast",
            json!({ "type": "error", "message": "permissions.roles.system_locked" }),
        );

    app.delete(&path)
        .acting_as(&manager)
        .follow_redirects()
        .await
        .assert_inertia()
        .component("vendor/permissions/roles/Index")
        .flash(
            "toast",
            json!({ "type": "error", "message": "permissions.roles.system_locked" }),
        );

    app.put(&path)
        .acting_as(&manager)
        .form([("name", "")])
        .await
        .assert_invalid(&["name"]);

    let administrator = Role::find_or_fail(administrator.id).await?;
    assert_eq!(administrator.name, "Administrator");
    assert!(administrator.is_system);
    assert!(
        !db::table("role_permissions")
            .filter(col("role_id").eq(administrator.id))
            .exists()
            .await?
    );

    Ok(())
}

#[laravel::test(app = common::create)]
async fn only_users_who_may_manage_roles_reach_a_system_role(app: Application) -> laravel::Result<()> {
    let administrator = administrator().await?;
    let path = format!("/admin/roles/{}", administrator.id);
    let bob = User::named("Bob").await?;

    app.put(&path).form([("name", "Renamed")]).await.assert_unauthorized();
    app.delete(&path).await.assert_unauthorized();
    app.put(&path)
        .acting_as(&bob)
        .form([("name", "Renamed")])
        .await
        .assert_not_found();
    app.delete(&path).acting_as(&bob).await.assert_not_found();

    app.assert_database_has(
        "roles",
        json!({ "id": administrator.id, "name": "Administrator", "is_system": true }),
    )
    .await;

    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_application_checks_kept_permissions_of_any_change(_app: Application) -> laravel::Result<()> {
    let kept = laravel::resolve::<KeptForSelf>().await?;
    let ada = User::named("Ada").await?;
    ada.give_permission(&MANAGE_ROLES).await?;
    ada.give_permission(&VIEW_CONTACTS).await?;

    let before = kept.held_by(&ada).await?;
    assert_eq!(before, [MANAGE_ROLES]);

    ada.sync_permissions(&[MANAGE_ROLES]).await?;
    kept.ensure_still_held_by(&ada, &before).await?;

    // Refused inside a transaction, the change is undone, and so is what the request remembered of it.
    let refused = Box::pin(laravel::db::transaction(async |_| {
        ada.sync_permissions(&[]).await?;
        kept.ensure_still_held_by(&ada, &before).await
    }))
    .await;
    assert!(refused.is_err());
    assert!(ada.has_permission(&MANAGE_ROLES).await?);

    let root = create!(User {
        name: "Root",
        password: "secret",
        is_super_admin: true
    })
    .await?;
    assert_eq!(kept.held_by(&root).await?, Vec::new());

    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_role_form_grants_only_what_its_user_holds(app: Application) -> laravel::Result<()> {
    let ada = manager().await?;
    ada.give_permission(&VIEW_CONTACTS).await?;

    app.post("/admin/roles")
        .acting_as(&ada)
        .form([("name", "Cleaners"), ("permissions[]", "crm.contacts.delete")])
        .await
        .assert_invalid_messages(&[("permissions", GRANT_EXCEEDS_OWN)]);
    assert_eq!(Role::query().count().await?, 0);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_role_form_takes_only_what_its_user_holds(app: Application) -> laravel::Result<()> {
    let ada = manager().await?;
    ada.give_permission(&VIEW_CONTACTS).await?;
    let cleaners = create!(Role { name: "Cleaners" }).await?;
    cleaners.sync_permissions(&[VIEW_CONTACTS, DELETE_CONTACTS]).await?;

    app.put(format!("/admin/roles/{}", cleaners.id))
        .acting_as(&ada)
        .form([("name", "Cleaners"), ("permissions[]", "crm.contacts.view")])
        .await
        .assert_invalid_messages(&[("permissions", TAKING_EXCEEDS_OWN)]);
    app.delete(format!("/admin/roles/{}", cleaners.id))
        .acting_as(&ada)
        .await
        .assert_invalid_messages(&[("permissions", TAKING_EXCEEDS_OWN)]);

    assert_eq!(
        Vec::from_iter(Role::find_or_fail(cleaners.id).await?.permissions().await?),
        [DELETE_CONTACTS, VIEW_CONTACTS]
    );

    Ok(())
}

/// The shadcn/ui components the pages use, as an application that has them keeps them.
const SHADCN: [&str; 6] = ["alert", "badge", "button", "checkbox", "field", "input"];

fn base_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name)
}

/// An application in a folder of its own, emptied at the start of each run (a folder that can't be emptied fails
/// the test that finds files in it).
fn in_folder(name: &str) -> Application {
    let _ = fs::remove_dir_all(base_path(name));
    common::configure()
        .with_envs([("APP_BASE_PATH", base_path(name).to_string_lossy().into_owned())])
        .create()
}

fn with_shadcn() -> Application {
    in_folder("permissions-ui")
}

fn without_field() -> Application {
    in_folder("permissions-ui-without-field")
}

fn shadcn_components(js: &Path, names: &[&str]) -> std::io::Result<()> {
    fs::create_dir_all(js.join("components/ui"))?;
    for name in names {
        fs::write(js.join(format!("components/ui/{name}.tsx")), "export {};")?;
    }

    Ok(())
}

#[laravel::test(app = with_shadcn)]
async fn the_command_writes_the_pages_and_replaces_an_older_copy(app: Application) -> laravel::Result<()> {
    let js = base_path("permissions-ui").join("resources/js");
    shadcn_components(&js, &SHADCN)?;
    let left_over = js.join("vendor/permissions/old/Removed.tsx");
    fs::create_dir_all(left_over.parent().expect("a folder"))?;
    fs::write(
        &left_over,
        "// Generated by laravel-rust-permissions 0.0.1. Don't edit this file.\n",
    )?;
    fs::write(js.join("app.tsx"), "// the application's own")?;

    app.command("permissions:ui").await.assert_successful();

    assert!(!left_over.exists());
    assert!(!js.join("vendor/permissions/old").exists());
    assert_eq!(fs::read_to_string(js.join("app.tsx"))?, "// the application's own");
    let index = fs::read_to_string(js.join("pages/vendor/permissions/roles/Index.tsx"))?;
    assert!(
        index.starts_with("// Generated by laravel-rust-permissions "),
        "{index}"
    );
    assert_ui_current(&js);

    fs::write(js.join("vendor/permissions/i18n.ts"), "// changed by hand")?;
    let outdated = std::panic::catch_unwind(|| assert_ui_current(&js)).expect_err("a changed file");
    let message = outdated.downcast_ref::<String>().expect("a message");
    assert!(message.contains("vendor/permissions/i18n.ts"), "{message}");
    assert!(message.ends_with("Run `laravel permissions:ui`."), "{message}");

    Ok(())
}

#[laravel::test(app = without_field)]
async fn the_command_names_the_missing_shadcn_components_and_writes_nothing(app: Application) -> laravel::Result<()> {
    let js = base_path("permissions-ui-without-field").join("resources/js");
    shadcn_components(&js, &["alert", "badge", "button", "input"])?;

    app.command("permissions:ui")
        .await
        .assert_failed()
        .assert_error_output_contains("checkbox, field")
        .assert_error_output_contains("`npx shadcn@latest add checkbox field`");

    assert!(!js.join("pages/vendor/permissions").exists());

    Ok(())
}

fn with_own_files() -> Application {
    in_folder("permissions-ui-own-files")
}

#[laravel::test(app = with_own_files)]
async fn the_command_replaces_no_file_of_the_applications_own(app: Application) -> laravel::Result<()> {
    let js = base_path("permissions-ui-own-files").join("resources/js");
    shadcn_components(&js, &SHADCN)?;
    let own_page = js.join("pages/vendor/permissions/roles/Index.tsx");
    fs::create_dir_all(own_page.parent().expect("a folder"))?;
    fs::write(&own_page, "// my own roles page")?;
    let own_note = js.join("vendor/permissions/notes.md");
    fs::create_dir_all(own_note.parent().expect("a folder"))?;
    fs::write(&own_note, "mine")?;

    app.command("permissions:ui")
        .await
        .assert_failed()
        .assert_error_output_contains("pages/vendor/permissions/roles/Index.tsx")
        .assert_error_output_contains("doesn't start with the line that says the command wrote it")
        .assert_error_output_contains("Move or delete it, then run `laravel permissions:ui` again.");

    assert_eq!(fs::read_to_string(&own_page)?, "// my own roles page");
    assert!(!js.join("vendor/permissions/i18n.ts").exists());

    fs::remove_file(&own_page)?;
    app.command("permissions:ui").await.assert_successful();
    assert_eq!(fs::read_to_string(&own_note)?, "mine");

    Ok(())
}

fn with_links() -> Application {
    in_folder("permissions-ui-links")
}

#[cfg(unix)]
#[laravel::test(app = with_links)]
async fn the_command_writes_through_no_symbolic_link(app: Application) -> laravel::Result<()> {
    use std::os::unix::fs::symlink;

    let base = base_path("permissions-ui-links");
    let js = base.join("resources/js");
    shadcn_components(&js, &SHADCN)?;
    let elsewhere = base.join("elsewhere");
    fs::create_dir_all(&elsewhere)?;
    fs::create_dir_all(js.join("vendor"))?;
    symlink(&elsewhere, js.join("vendor/permissions"))?;

    app.command("permissions:ui")
        .await
        .assert_failed()
        .assert_error_output_contains("vendor/permissions (a symbolic link");

    assert_eq!(fs::read_dir(&elsewhere)?.count(), 0);
    assert!(!js.join("pages/vendor/permissions").exists());

    fs::remove_file(js.join("vendor/permissions"))?;
    let index = js.join("pages/vendor/permissions/roles/Index.tsx");
    fs::create_dir_all(index.parent().expect("a folder"))?;
    let target = elsewhere.join("target.tsx");
    fs::write(&target, "// elsewhere")?;
    symlink(
        &target,
        js.join("pages/vendor/permissions/roles/Index.tsx.permissions-tmp"),
    )?;

    app.command("permissions:ui")
        .await
        .assert_failed()
        .assert_error_output_contains("Index.tsx.permissions-tmp (a symbolic link");

    assert_eq!(fs::read_to_string(&target)?, "// elsewhere");
    assert!(!index.exists());

    Ok(())
}
