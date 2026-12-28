//! The routes for managing roles, as a client that asks for JSON uses them, with or without the `ui` feature, and
//! the `administration` switch in front of them.

mod common;

use common::{DELETE_CONTACTS, MANAGE_ROLES, User, VIEW_CONTACTS};
use laravel::db::{self, Values};
use laravel::feature;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel_rust_permissions::{
    GRANT_EXCEEDS_OWN, HasPermissions, NAME_TAKEN, PERMISSIONS_AS_LIST, Permission, Role, SYSTEM_ROLE_LOCKED,
    administration,
};

const JSON: (&str, &str) = ("accept", "application/json");

async fn manager() -> laravel::Result<User> {
    let user = User::named("Ada").await?;
    user.give_permission(&MANAGE_ROLES).await?;
    user.give_permission(&VIEW_CONTACTS).await?;

    Ok(user)
}

#[laravel::test(app = common::create)]
async fn a_guest_and_someone_without_the_permission_get_no_roles(app: Application) -> laravel::Result<()> {
    app.get("/admin/roles")
        .header(JSON.0, JSON.1)
        .await
        .assert_unauthorized();
    app.get("/admin/roles")
        .header(JSON.0, JSON.1)
        .acting_as(&User::named("Grace").await?)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_list_and_a_role_come_as_json(app: Application) -> laravel::Result<()> {
    let sales = create!(Role { name: "Sales" }).await?;
    sales.sync_permissions(&[VIEW_CONTACTS, DELETE_CONTACTS]).await?;
    // A permission of a module the application no longer has, which grants nothing and so isn't counted.
    let old = create!(Role { name: "Old" }).await?;
    db::table("role_permissions")
        .insert(Values::new().set("role_id", old.id).set("permission", "crm.removed"))
        .await?;
    create!(Role {
        name: "Administrator",
        is_system: true
    })
    .await?;
    let ada = manager().await?;

    app.get("/admin/roles?sort=permissions&direction=desc")
        .header(JSON.0, JSON.1)
        .acting_as(&ada)
        .await
        .assert_ok()
        .assert_json(json!([
            { "name": "Administrator", "is_system": true, "permissions": 3 },
            { "name": "Sales", "is_system": false, "permissions": 2 },
            { "name": "Old", "is_system": false, "permissions": 0 },
        ]))
        .assert_json_count(3);

    app.get(format!("/admin/roles/{}", sales.id))
        .header(JSON.0, JSON.1)
        .acting_as(&ada)
        .await
        .assert_ok()
        .assert_json(json!({
            "id": sales.id,
            "name": "Sales",
            "is_system": false,
            "permissions": ["crm.contacts.delete", "crm.contacts.view"],
        }));

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_role_is_created_changed_and_deleted_as_json(app: Application) -> laravel::Result<()> {
    let ada = manager().await?;

    let created = app
        .post("/admin/roles")
        .header(JSON.0, JSON.1)
        .acting_as(&ada)
        .json(json!({ "name": "Sales", "permissions": ["crm.contacts.view"] }))
        .await;
    created
        .assert_created()
        .assert_json(json!({ "name": "Sales", "permissions": ["crm.contacts.view"] }));
    let sales = Role::query().filter(Role::name.eq("Sales")).first_or_fail().await?;
    assert_eq!(Vec::from_iter(sales.permissions().await?), [VIEW_CONTACTS]);

    app.put(format!("/admin/roles/{}", sales.id))
        .header(JSON.0, JSON.1)
        .acting_as(&ada)
        .json(json!({ "name": "Field sales", "permissions": [] }))
        .await
        .assert_ok()
        .assert_json(json!({ "id": sales.id, "name": "Field sales", "permissions": [] }));
    let renamed = Role::find_or_fail(sales.id).await?;
    assert_eq!(renamed.name, "Field sales");
    assert_eq!(Vec::from_iter(renamed.permissions().await?), Vec::<Permission>::new());

    app.delete(format!("/admin/roles/{}", sales.id))
        .header(JSON.0, JSON.1)
        .acting_as(&ada)
        .await
        .assert_no_content();
    app.assert_model_missing(&renamed).await;

    Ok(())
}

#[laravel::test(app = common::create)]
async fn invalid_input_and_a_system_role_get_the_errors_by_field(app: Application) -> laravel::Result<()> {
    let ada = manager().await?;
    create!(Role { name: "Sales" }).await?;
    let administrator = create!(Role {
        name: "Administrator",
        is_system: true
    })
    .await?;

    app.post("/admin/roles")
        .header(JSON.0, JSON.1)
        .acting_as(&ada)
        .json(json!({ "name": "Sales", "permissions": [] }))
        .await
        .assert_unprocessable()
        .assert_json_path("errors.name.0", NAME_TAKEN);
    app.post("/admin/roles")
        .header(JSON.0, JSON.1)
        .acting_as(&ada)
        .json(json!({ "name": "Sales\u{2800}", "permissions": [] }))
        .await
        .assert_unprocessable()
        .assert_json_path("errors.name.0", NAME_TAKEN);
    app.post("/admin/roles")
        .header(JSON.0, JSON.1)
        .acting_as(&ada)
        .json(json!({ "name": "Cleanup", "permissions": ["crm.contacts.delete"] }))
        .await
        .assert_unprocessable()
        .assert_json_path("errors.permissions.0", GRANT_EXCEEDS_OWN);
    assert_eq!(Role::query().count().await?, 2);

    app.put(format!("/admin/roles/{}", administrator.id))
        .header(JSON.0, JSON.1)
        .acting_as(&ada)
        .json(json!({ "name": "Renamed", "permissions": [] }))
        .await
        .assert_unprocessable()
        .assert_json_path("errors.role.0", SYSTEM_ROLE_LOCKED);
    app.delete(format!("/admin/roles/{}", administrator.id))
        .header(JSON.0, JSON.1)
        .acting_as(&ada)
        .await
        .assert_unprocessable()
        .assert_json_path("errors.role.0", SYSTEM_ROLE_LOCKED);
    assert_eq!(Role::find_or_fail(administrator.id).await?.name, "Administrator");

    Ok(())
}

#[laravel::test(app = common::create)]
async fn switched_off_the_routes_are_missing_and_checks_still_work(app: Application) -> laravel::Result<()> {
    let ada = manager().await?;
    let sales = create!(Role { name: "Sales" }).await?;
    feature::deactivate(administration).await?;

    app.get("/admin/roles")
        .header(JSON.0, JSON.1)
        .acting_as(&ada)
        .await
        .assert_not_found();
    app.delete(format!("/admin/roles/{}", sales.id))
        .header(JSON.0, JSON.1)
        .acting_as(&ada)
        .await
        .assert_not_found();
    app.assert_model_exists(&sales).await;
    assert_eq!(laravel_rust_permissions::menu().await?, Vec::new());
    app.get("/contacts").acting_as(&ada).await.assert_ok();

    feature::activate(administration).await?;
    app.get("/admin/roles")
        .header(JSON.0, JSON.1)
        .acting_as(&ada)
        .await
        .assert_ok();

    Ok(())
}

/// The guide says so.
#[laravel::test(app = common::create)]
async fn purging_every_flag_switches_the_routes_on_again(app: Application) -> laravel::Result<()> {
    let ada = manager().await?;
    let roles = async || app.get("/admin/roles").header(JSON.0, JSON.1).acting_as(&ada).await;
    feature::deactivate(administration).await?;

    app.command("feature:purge --except-defined").await.assert_successful();
    roles().await.assert_not_found();
    app.command("feature:purge --except permissions")
        .await
        .assert_successful();
    roles().await.assert_not_found();

    app.command("feature:purge").await.assert_successful();
    roles().await.assert_ok();

    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_menu_names_the_roles_page_where_it_is_mounted(_app: Application) -> laravel::Result<()> {
    let [roles] = laravel_rust_permissions::menu().await?.try_into().expect("one page");

    assert_eq!(roles.label, "permissions.roles.title");
    assert!(roles.href.ends_with("/admin/roles"), "{}", roles.href);
    assert_eq!(roles.flag, "permissions");

    Ok(())
}

#[laravel::test(app = common::create)]
async fn put_replaces_all_and_patch_keeps_the_permissions_it_leaves_out(app: Application) -> laravel::Result<()> {
    let ada = manager().await?;
    let sales = create!(Role { name: "Sales" }).await?;
    sales.grant(&VIEW_CONTACTS).await?;
    let path = format!("/admin/roles/{}", sales.id);
    let granted = async || -> laravel::Result<Vec<Permission>> {
        Ok(Vec::from_iter(Role::find_or_fail(sales.id).await?.permissions().await?))
    };

    for body in [
        json!({ "name": "Field sales" }),
        json!({ "name": "Field sales", "permissions": null }),
    ] {
        app.put(&path)
            .header(JSON.0, JSON.1)
            .acting_as(&ada)
            .json(body)
            .await
            .assert_unprocessable()
            .assert_json_path("errors.permissions.0", PERMISSIONS_AS_LIST);
    }
    app.patch(&path)
        .header(JSON.0, JSON.1)
        .acting_as(&ada)
        .json(json!({ "name": "Field sales", "permissions": null }))
        .await
        .assert_unprocessable()
        .assert_json_path("errors.permissions.0", PERMISSIONS_AS_LIST);
    for body in [
        json!({ "name": "Support" }),
        json!({ "name": "Support", "permissions": null }),
    ] {
        app.post("/admin/roles")
            .header(JSON.0, JSON.1)
            .acting_as(&ada)
            .json(body)
            .await
            .assert_unprocessable()
            .assert_json_path("errors.permissions.0", PERMISSIONS_AS_LIST);
    }
    assert_eq!(Role::query().count().await?, 1);
    assert_eq!(Role::find_or_fail(sales.id).await?.name, "Sales");
    assert_eq!(granted().await?, [VIEW_CONTACTS]);

    app.patch(&path)
        .header(JSON.0, JSON.1)
        .acting_as(&ada)
        .json(json!({ "name": "Field sales" }))
        .await
        .assert_ok()
        .assert_json_path("permissions", json!(["crm.contacts.view"]));
    assert_eq!(Role::find_or_fail(sales.id).await?.name, "Field sales");
    assert_eq!(granted().await?, [VIEW_CONTACTS]);

    app.patch(&path)
        .header(JSON.0, JSON.1)
        .acting_as(&ada)
        .json(json!({ "name": "Field sales", "permissions": [] }))
        .await
        .assert_ok();
    assert_eq!(granted().await?, Vec::<Permission>::new());

    app.put(&path)
        .header(JSON.0, JSON.1)
        .acting_as(&ada)
        .json(json!({ "name": "Field sales", "permissions": ["crm.contacts.view"] }))
        .await
        .assert_ok();
    assert_eq!(granted().await?, [VIEW_CONTACTS]);

    Ok(())
}
