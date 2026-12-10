//! A group the catalog declares but has switched off, as an application does for a module that is off right now.
#![cfg(feature = "ui")]

mod common;

use common::{CurrentPassword, DELETE_CONTACTS, MANAGE_ROLES, ROBOT_TABLES, Robot, User, VIEW_CONTACTS};
use laravel::db::{self, Values, col};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::validation::Sometimes;
use laravel_rust_permissions::{
    Catalog, HasPermissions, Permission, PermissionGroup, PermissionsServiceProvider, Role, RoleChanges,
};

const SEND_INVOICES: Permission = Permission::new("invoices.send", "Send invoices");
const INVOICES: PermissionGroup = PermissionGroup::new("Invoices", &[SEND_INVOICES]);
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

fn with_a_switched_off_permission_declared_again() -> Application {
    const SEND: Permission = Permission::new("invoices.send", "Send");

    common::configure_with(PermissionsServiceProvider::new::<User>(
        Catalog::new([PermissionGroup::new("Billing", &[SEND])]).switched_off([INVOICES]),
    ))
    .create()
}

#[laravel::test(app = with_a_switched_off_permission_declared_again)]
#[should_panic(expected = "The permission `invoices.send` is declared twice in the catalog.")]
async fn the_application_doesnt_start_with_a_switched_off_permission_declared_again(app: Application) {
    app.command("permissions:roles").await.assert_failed();
}
