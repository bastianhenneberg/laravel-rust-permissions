//! A group the catalog declares but has switched off, as an application does for a module that is off right now.
#![cfg(feature = "ui")]

mod common;

use common::{CurrentPassword, DELETE_CONTACTS, MANAGE_ROLES, ROBOT_TABLES, Robot, User, VIEW_CONTACTS};
use laravel::db::{self, Values, col};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::validation::InvalidInput;
use laravel::validation::Sometimes;
use laravel_rust_permissions::{
    Access, Catalog, GRANT_EXCEEDS_OWN, HasPermissions, Permission, PermissionGroup, PermissionsServiceProvider, Role,
    RoleChanges, TAKING_EXCEEDS_OWN, ensure_may_grant_to, held_beyond, may_change, text,
};

const SEND_INVOICES: Permission = Permission::new("invoices.send", text!("Send invoices"));
const INVOICES: PermissionGroup = PermissionGroup::new(text!("Invoices"), &[SEND_INVOICES]);
/// What an earlier version of the application declared, and none declares any more.
const REMOVED: &str = "crm.contacts.export";

const JSON: (&str, &str) = ("accept", "application/json");

fn with_invoices_switched_off() -> Application {
    common::configure_with(
        PermissionsServiceProvider::new::<User>(common::catalog().switched_off([INVOICES]))
            .keep_for_self([MANAGE_ROLES])
            .confirm_passwords_with(CurrentPassword)
            .other_holders([ROBOT_TABLES]),
    )
    .create()
}

async fn store(table: &str, key: &str, id: i64, permission: &str) -> laravel::Result<()> {
    db::table(table)
        .insert(Values::new().set(key, id).set("permission", permission))
        .await?;

    Ok(())
}

async fn stored(table: &str, key: &str, id: i64, permission: &str) -> laravel::Result<bool> {
    let count = db::table(table)
        .filter(col(key).eq(id) & col("permission").eq(permission))
        .count()
        .await?;

    Ok(count == 1)
}

async fn manager() -> laravel::Result<User> {
    let manager = User::named("Ada").await?;
    manager
        .sync_permissions(&[MANAGE_ROLES, VIEW_CONTACTS, DELETE_CONTACTS])
        .await?;

    Ok(manager)
}

#[laravel::test(app = with_invoices_switched_off)]
async fn a_switched_off_permission_grants_nothing_and_no_form_offers_it(app: Application) -> laravel::Result<()> {
    let billing = create!(Role { name: "Billing" }).await?;
    store("role_permissions", "role_id", billing.id, SEND_INVOICES.name()).await?;
    let bob = User::named("Bob").await?;
    bob.assign_role(&billing).await?;
    store("user_permissions", "user_id", bob.id, SEND_INVOICES.name()).await?;
    let administrator = create!(Role {
        name: "Administrator",
        is_system: true
    })
    .await?;
    let carol = User::named("Carol").await?;
    carol.assign_role(&administrator).await?;
    let manager = manager().await?;

    assert!(!bob.has_permission(&SEND_INVOICES).await?);
    assert!(!bob.can(SEND_INVOICES, ()).await?);
    assert!(bob.permissions().await?.is_empty());
    assert_eq!(billing.permissions().await?, []);
    assert!(!carol.has_permission(&SEND_INVOICES).await?);
    assert!(!carol.can(SEND_INVOICES, ()).await?);
    assert_eq!(
        Vec::from_iter(carol.permissions().await?),
        [MANAGE_ROLES, DELETE_CONTACTS, VIEW_CONTACTS]
    );
    assert_eq!(
        administrator.permissions().await?,
        [MANAGE_ROLES, DELETE_CONTACTS, VIEW_CONTACTS]
    );

    app.get("/admin/roles")
        .header(JSON.0, JSON.1)
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_json(json!([
            { "name": "Administrator", "is_system": true, "permissions": 3 },
            { "name": "Billing", "is_system": false, "permissions": 0 },
        ]));
    app.get(format!("/admin/roles/{}/edit", billing.id))
        .acting_as(&manager)
        .await
        .assert_inertia()
        .equals("granted", json!([]))
        .has_count("groups", 2)
        .equals("groups.0.label", "CRM")
        .equals("groups.1.label", "Administration");
    app.put(format!("/admin/roles/{}", billing.id))
        .header(JSON.0, JSON.1)
        .acting_as(&manager)
        .json(json!({ "name": "Billing", "permissions": ["invoices.send"] }))
        .await
        .assert_unprocessable();

    Ok(())
}

#[laravel::test(app = with_invoices_switched_off)]
async fn saving_a_role_keeps_a_switched_off_permission_and_drops_a_removed_one(
    app: Application,
) -> laravel::Result<()> {
    let sales = create!(Role { name: "Sales" }).await?;
    sales.grant(&VIEW_CONTACTS).await?;
    store("role_permissions", "role_id", sales.id, SEND_INVOICES.name()).await?;
    store("role_permissions", "role_id", sales.id, REMOVED).await?;

    app.put(format!("/admin/roles/{}", sales.id))
        .acting_as(&manager().await?)
        .form([("name", "Field sales"), ("permissions[]", "crm.contacts.delete")])
        .await
        .assert_redirect_to("/admin/roles");

    assert_eq!(
        Role::find_or_fail(sales.id).await?.permissions().await?,
        [DELETE_CONTACTS]
    );
    assert!(stored("role_permissions", "role_id", sales.id, SEND_INVOICES.name()).await?);
    assert!(!stored("role_permissions", "role_id", sales.id, REMOVED).await?);

    Ok(())
}

#[laravel::test(app = with_invoices_switched_off)]
async fn every_way_of_replacing_permissions_keeps_the_switched_off_ones(_app: Application) -> laravel::Result<()> {
    let super_admin = create!(User {
        name: "Root",
        password: "secret",
        is_super_admin: true
    })
    .await?;
    let mut sales = create!(Role { name: "Sales" }).await?;
    let support = create!(Role { name: "Support" }).await?;
    let ada = User::named("Ada").await?;
    let robot = create!(Robot {
        id: ada.id,
        name: "Importer"
    })
    .await?;
    for (table, key, id) in [
        ("role_permissions", "role_id", sales.id),
        ("role_permissions", "role_id", support.id),
        ("user_permissions", "user_id", ada.id),
        (ROBOT_TABLES.permissions, ROBOT_TABLES.key, robot.id),
    ] {
        store(table, key, id, SEND_INVOICES.name()).await?;
        store(table, key, id, REMOVED).await?;
    }

    sales
        .change_as(
            &super_admin,
            &RoleChanges {
                name: "Field sales".to_owned(),
                permissions: Sometimes::Present(vec!["crm.contacts.view".to_owned()]),
            },
        )
        .await?;
    support.sync_permissions(&[]).await?;
    ada.sync_permissions(&[VIEW_CONTACTS]).await?;
    robot.sync_permissions(&[]).await?;

    assert_eq!(sales.permissions().await?, [VIEW_CONTACTS]);
    assert_eq!(Vec::from_iter(ada.direct_permissions().await?), [VIEW_CONTACTS]);
    for (table, key, id) in [
        ("role_permissions", "role_id", sales.id),
        ("role_permissions", "role_id", support.id),
        ("user_permissions", "user_id", ada.id),
        (ROBOT_TABLES.permissions, ROBOT_TABLES.key, robot.id),
    ] {
        assert!(stored(table, key, id, SEND_INVOICES.name()).await?, "{table} lost it");
        assert!(!stored(table, key, id, REMOVED).await?, "{table} kept it");
    }

    Ok(())
}

#[laravel::test(app = common::create)]
async fn without_switched_off_groups_saving_drops_what_the_catalog_doesnt_declare(
    _app: Application,
) -> laravel::Result<()> {
    let sales = create!(Role { name: "Sales" }).await?;
    store("role_permissions", "role_id", sales.id, SEND_INVOICES.name()).await?;
    let ada = User::named("Ada").await?;
    store("user_permissions", "user_id", ada.id, SEND_INVOICES.name()).await?;

    sales.sync_permissions(&[VIEW_CONTACTS]).await?;
    ada.sync_permissions(&[]).await?;

    assert!(!stored("role_permissions", "role_id", sales.id, SEND_INVOICES.name()).await?);
    assert!(!stored("user_permissions", "user_id", ada.id, SEND_INVOICES.name()).await?);

    Ok(())
}

fn refusal(result: laravel::Result<()>) -> Vec<(String, String)> {
    let Err(error) = result else {
        return Vec::new();
    };

    error
        .downcast_ref::<InvalidInput>()
        .into_iter()
        .flat_map(InvalidInput::errors)
        .flat_map(|(field, messages)| messages.iter().map(move |message| (field.clone(), message.clone())))
        .collect()
}

#[laravel::test(app = with_invoices_switched_off)]
async fn nobody_gives_themselves_a_role_with_a_switched_off_permission_they_dont_hold(
    _app: Application,
) -> laravel::Result<()> {
    let billing = create!(Role { name: "Billing" }).await?;
    store("role_permissions", "role_id", billing.id, SEND_INVOICES.name()).await?;
    let ada = manager().await?;

    let refused = ensure_may_grant_to(&ada, &ada, std::slice::from_ref(&billing), &[]).await;

    assert_eq!(refusal(refused), [("roles".to_owned(), GRANT_EXCEEDS_OWN.to_owned())]);

    Ok(())
}

#[laravel::test(app = with_invoices_switched_off)]
async fn whoever_holds_a_switched_off_permission_may_give_a_role_with_it(_app: Application) -> laravel::Result<()> {
    let billing = create!(Role { name: "Billing" }).await?;
    store("role_permissions", "role_id", billing.id, SEND_INVOICES.name()).await?;
    let ada = manager().await?;
    store("user_permissions", "user_id", ada.id, SEND_INVOICES.name()).await?;
    let bob = User::named("Bob").await?;

    ensure_may_grant_to(&ada, &bob, std::slice::from_ref(&billing), &[]).await?;

    Ok(())
}

#[laravel::test(app = with_invoices_switched_off)]
async fn nobody_deletes_a_role_with_a_switched_off_permission_they_dont_hold(app: Application) -> laravel::Result<()> {
    let billing = create!(Role { name: "Billing" }).await?;
    store("role_permissions", "role_id", billing.id, SEND_INVOICES.name()).await?;
    let ada = manager().await?;

    let refused = billing.clone().delete_as(&ada).await;

    assert_eq!(
        refusal(refused),
        [("switched_off".to_owned(), TAKING_EXCEEDS_OWN.to_owned())]
    );
    app.delete(format!("/admin/roles/{}", billing.id))
        .acting_as(&ada)
        .await
        .assert_invalid_messages(&[("switched_off", TAKING_EXCEEDS_OWN)]);
    app.delete(format!("/admin/roles/{}", billing.id))
        .header(JSON.0, JSON.1)
        .acting_as(&ada)
        .await
        .assert_unprocessable()
        .assert_json_path("errors.switched_off.0", TAKING_EXCEEDS_OWN);
    app.assert_model_exists(&billing).await;

    ada.give_permission(&SEND_INVOICES).await?;
    billing.clone().delete_as(&ada).await?;
    app.assert_model_missing(&billing).await;

    Ok(())
}

/// A role refused for what it grants is refused on `permissions`, whatever it stores of switched-off groups besides.
#[laravel::test(app = with_invoices_switched_off)]
async fn a_deletion_refused_for_what_the_role_grants_is_refused_on_its_permissions(
    app: Application,
) -> laravel::Result<()> {
    let billing = create!(Role { name: "Billing" }).await?;
    billing.grant(&DELETE_CONTACTS).await?;
    store("role_permissions", "role_id", billing.id, SEND_INVOICES.name()).await?;
    let ada = User::named("Ada").await?;
    ada.sync_permissions(&[MANAGE_ROLES]).await?;

    assert_eq!(
        refusal(billing.clone().delete_as(&ada).await),
        [("permissions".to_owned(), TAKING_EXCEEDS_OWN.to_owned())]
    );
    app.assert_model_exists(&billing).await;

    Ok(())
}

#[laravel::test(app = with_invoices_switched_off)]
async fn nobody_changes_an_account_holding_a_switched_off_permission_they_dont(
    _app: Application,
) -> laravel::Result<()> {
    let billing = create!(Role { name: "Billing" }).await?;
    store("role_permissions", "role_id", billing.id, SEND_INVOICES.name()).await?;
    let ada = manager().await?;
    let bob = User::named("Bob").await?;
    bob.assign_role(&billing).await?;

    assert_eq!(held_beyond(&ada, &bob).await?, [SEND_INVOICES]);
    assert!(!may_change(&ada, &bob).await?);

    ada.give_permission(&SEND_INVOICES).await?;
    assert_eq!(held_beyond(&ada, &bob).await?, []);
    assert!(may_change(&ada, &bob).await?);

    Ok(())
}

#[laravel::test(app = with_invoices_switched_off)]
async fn the_forms_show_the_switched_off_permissions_stored(app: Application) -> laravel::Result<()> {
    let billing = create!(Role { name: "Billing" }).await?;
    billing.grant(&VIEW_CONTACTS).await?;
    store("role_permissions", "role_id", billing.id, SEND_INVOICES.name()).await?;
    store("role_permissions", "role_id", billing.id, REMOVED).await?;
    let bob = User::named("Bob").await?;
    store("user_permissions", "user_id", bob.id, SEND_INVOICES.name()).await?;

    app.get(format!("/admin/roles/{}/edit", billing.id))
        .acting_as(&manager().await?)
        .await
        .assert_inertia()
        .equals("granted", json!(["crm.contacts.view"]))
        .equals("not_held", json!(["invoices.send"]))
        .equals(
            "switched_off",
            json!([{ "name": "invoices.send", "label": "Send invoices" }]),
        );
    let access = json!(Access::of(Some(&bob), &common::catalog().switched_off([INVOICES])).await?);
    assert_eq!(access["direct"], json!([]));
    assert_eq!(
        access["switched_off"],
        json!([{ "name": "invoices.send", "label": "Send invoices" }])
    );

    Ok(())
}

/// The form names what the person looking doesn't hold of the role, as only they may delete it who hold all of it.
#[laravel::test(app = with_invoices_switched_off)]
async fn the_role_form_names_what_the_person_looking_doesnt_hold(app: Application) -> laravel::Result<()> {
    let billing = create!(Role { name: "Billing" }).await?;
    billing.grant(&VIEW_CONTACTS).await?;
    billing.grant(&DELETE_CONTACTS).await?;
    store("role_permissions", "role_id", billing.id, SEND_INVOICES.name()).await?;
    let ada = User::named("Ada").await?;
    ada.sync_permissions(&[MANAGE_ROLES, VIEW_CONTACTS]).await?;
    let root = create!(User {
        name: "Root",
        password: "secret",
        is_super_admin: true
    })
    .await?;

    app.get(format!("/admin/roles/{}/edit", billing.id))
        .acting_as(&ada)
        .await
        .assert_inertia()
        .equals("not_held", json!(["crm.contacts.delete", "invoices.send"]));
    app.get(format!("/admin/roles/{}/edit", billing.id))
        .acting_as(&root)
        .await
        .assert_inertia()
        .equals("not_held", json!([]));
    app.get("/admin/roles/create")
        .acting_as(&ada)
        .await
        .assert_inertia()
        .equals("not_held", json!([]));

    Ok(())
}

/// `sync_permissions` takes any permission, one of a switched-off group or one no module declares any more too, and
/// writes each it is given once, whether the role stores it already or not. Of those it leaves out, only the
/// switched-off ones stay, as with every save.
#[laravel::test(app = with_invoices_switched_off)]
async fn syncing_writes_each_permission_once_whatever_the_role_stores_already(
    _app: Application,
) -> laravel::Result<()> {
    const EXPORT: Permission = Permission::new(REMOVED, text!("Export"));
    // What the role stores, what it is given, and whether that is stored afterwards.
    let cases = [
        (Some(SEND_INVOICES), Some(SEND_INVOICES), true),
        (Some(SEND_INVOICES), None, true),
        (None, Some(SEND_INVOICES), true),
        (Some(EXPORT), Some(EXPORT), true),
        (Some(EXPORT), None, false),
        (None, Some(EXPORT), true),
        (Some(VIEW_CONTACTS), Some(VIEW_CONTACTS), true),
        (Some(VIEW_CONTACTS), None, false),
        (None, Some(VIEW_CONTACTS), true),
    ];

    for (index, (stored_before, given, kept)) in cases.into_iter().enumerate() {
        let permission = stored_before.or(given).map_or("", |permission| permission.name());
        let role = create!(Role {
            name: format!("Case {index}")
        })
        .await?;
        if stored_before.is_some() {
            store("role_permissions", "role_id", role.id, permission).await?;
        }

        role.sync_permissions(&[DELETE_CONTACTS].into_iter().chain(given).collect::<Vec<_>>())
            .await?;

        assert_eq!(
            stored("role_permissions", "role_id", role.id, permission).await?,
            kept,
            "{permission}, stored before: {}, given: {}",
            stored_before.is_some(),
            given.is_some()
        );
        assert!(stored("role_permissions", "role_id", role.id, DELETE_CONTACTS.name()).await?);
    }

    Ok(())
}

/// A role that grants one permission and stores two of a switched-off group says both, apart: counted together, the
/// list would promise more than the role grants, and counted as one, it would hide what grants again.
#[laravel::test(app = with_invoices_switched_off)]
async fn the_role_list_counts_the_switched_off_permissions_apart(app: Application) -> laravel::Result<()> {
    let billing = create!(Role { name: "Billing" }).await?;
    billing.grant(&VIEW_CONTACTS).await?;
    store("role_permissions", "role_id", billing.id, SEND_INVOICES.name()).await?;
    store("role_permissions", "role_id", billing.id, REMOVED).await?;
    create!(Role {
        name: "Administrator",
        is_system: true
    })
    .await?;
    let ada = manager().await?;

    app.get("/admin/roles")
        .header(JSON.0, JSON.1)
        .acting_as(&ada)
        .await
        .assert_ok()
        .assert_json(json!([
            { "name": "Administrator", "permissions": 3, "switched_off": 1 },
            { "name": "Billing", "permissions": 1, "switched_off": 1 },
        ]));

    app.get("/admin/roles")
        .acting_as(&ada)
        .await
        .assert_inertia()
        .equals("roles.1.switched_off", json!(1));

    Ok(())
}

fn with_a_switched_off_permission_declared_again() -> Application {
    const SEND: Permission = Permission::new("invoices.send", text!("Send"));

    common::configure_with(PermissionsServiceProvider::new::<User>(
        Catalog::new([PermissionGroup::new(text!("Billing"), &[SEND])]).switched_off([INVOICES]),
    ))
    .create()
}

#[laravel::test(app = with_a_switched_off_permission_declared_again)]
#[should_panic(expected = "The permission `invoices.send` is declared twice in the catalog.")]
async fn the_application_doesnt_start_with_a_switched_off_permission_declared_again(app: Application) {
    app.command("permissions:roles").await.assert_failed();
}
