//! Changing what people may do through a role takes the password of whoever changes it.

mod common;

use common::{CurrentPassword, MANAGE_ROLES, Robot, User, VIEW_CONTACTS, WRONG_PASSWORD, catalog};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel_rust_permissions::{
    HasPermissions, INVISIBLE_CHARACTERS, PASSWORD_REQUIRED, Permission, PermissionsServiceProvider, Role,
};

fn without_other_holders() -> Application {
    common::configure_with(
        PermissionsServiceProvider::new::<User>(catalog())
            .keep_for_self([MANAGE_ROLES])
            .confirm_passwords_with(CurrentPassword),
    )
    .create()
}

fn without_password_check() -> Application {
    common::configure_with(PermissionsServiceProvider::new::<User>(catalog()).keep_for_self([MANAGE_ROLES])).create()
}

async fn admin() -> laravel::Result<User> {
    let ada = User::named("Ada").await?;
    ada.give_permission(&MANAGE_ROLES).await?;
    ada.give_permission(&VIEW_CONTACTS).await?;

    Ok(ada)
}

/// "Sales", which Bob holds, granting nothing yet.
async fn held_by_bob() -> laravel::Result<(Role, User)> {
    let sales = create!(Role { name: "Sales" }).await?;
    let bob = User::named("Bob").await?;
    bob.assign_role(&sales).await?;

    Ok((sales, bob))
}

fn granting_contacts(password: Option<&str>) -> impl serde::Serialize {
    json!({ "name": "Sales", "permissions": ["crm.contacts.view"], "current_password": password })
}

#[laravel::test(app = common::create)]
async fn the_role_page_asks_for_the_password_before_changing_what_people_hold(app: Application) -> laravel::Result<()> {
    let ada = admin().await?;
    let (sales, bob) = held_by_bob().await?;

    for (password, error) in [(None, PASSWORD_REQUIRED), (Some("wrong"), WRONG_PASSWORD)] {
        app.put(format!("/admin/roles/{}", sales.id))
            .acting_as(&ada)
            .json(granting_contacts(password))
            .await
            .assert_invalid_messages(&[("current_password", error)]);
    }
    assert_eq!(Vec::from_iter(sales.permissions().await?), Vec::<Permission>::new());

    app.put(format!("/admin/roles/{}", sales.id))
        .acting_as(&ada)
        .json(granting_contacts(Some("secret")))
        .await
        .assert_ok();
    assert!(bob.has_permission(&VIEW_CONTACTS).await?);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn renaming_a_held_role_or_changing_one_nobody_holds_needs_no_password(app: Application) -> laravel::Result<()> {
    let ada = admin().await?;
    let (sales, _) = held_by_bob().await?;
    sales.grant(&VIEW_CONTACTS).await?;
    let unheld = create!(Role { name: "Support" }).await?;

    app.put(format!("/admin/roles/{}", sales.id))
        .acting_as(&ada)
        .json(json!({ "name": "Sales team", "permissions": ["crm.contacts.view"] }))
        .await
        .assert_ok();
    app.put(format!("/admin/roles/{}", unheld.id))
        .acting_as(&ada)
        .json(json!({ "name": "Support", "permissions": ["crm.contacts.view"] }))
        .await
        .assert_ok();
    app.delete(format!("/admin/roles/{}", unheld.id))
        .header("accept", "application/json")
        .acting_as(&ada)
        .await
        .assert_no_content();

    assert_eq!(Role::find_or_fail(sales.id).await?.name, "Sales team");
    app.assert_model_missing(&unheld).await;

    Ok(())
}

#[laravel::test(app = common::create)]
async fn deleting_a_held_role_takes_the_password(app: Application) -> laravel::Result<()> {
    let ada = admin().await?;
    let (sales, bob) = held_by_bob().await?;
    sales.grant(&VIEW_CONTACTS).await?;

    for (password, error) in [(None, PASSWORD_REQUIRED), (Some("wrong"), WRONG_PASSWORD)] {
        app.delete(format!("/admin/roles/{}", sales.id))
            .acting_as(&ada)
            .json(json!({ "current_password": password }))
            .await
            .assert_invalid_messages(&[("current_password", error)]);
    }
    assert_eq!(Vec::from_iter(sales.permissions().await?), [VIEW_CONTACTS]);

    app.delete(format!("/admin/roles/{}", sales.id))
        .acting_as(&ada)
        .json(json!({ "current_password": "secret" }))
        .await
        .assert_no_content();
    app.assert_model_missing(&sales).await;
    assert!(!bob.has_permission(&VIEW_CONTACTS).await?);

    Ok(())
}

// Checked before the save, so it counts even when someone is given the role while it's saved.
#[laravel::test(app = common::create)]
async fn a_password_sent_along_is_checked_where_none_is_needed(app: Application) -> laravel::Result<()> {
    let ada = admin().await?;
    let support = create!(Role { name: "Support" }).await?;

    app.put(format!("/admin/roles/{}", support.id))
        .acting_as(&ada)
        .json(json!({ "name": "Support", "permissions": ["crm.contacts.view"], "current_password": "wrong" }))
        .await
        .assert_invalid_messages(&[("current_password", WRONG_PASSWORD)]);
    app.delete(format!("/admin/roles/{}", support.id))
        .acting_as(&ada)
        .json(json!({ "current_password": "wrong" }))
        .await
        .assert_invalid_messages(&[("current_password", WRONG_PASSWORD)]);
    assert_eq!(Vec::from_iter(support.permissions().await?), Vec::<Permission>::new());
    app.assert_model_exists(&support).await;

    app.put(format!("/admin/roles/{}", support.id))
        .acting_as(&ada)
        .json(json!({ "name": "Support", "permissions": ["crm.contacts.view"], "current_password": "secret" }))
        .await
        .assert_ok();
    assert_eq!(Vec::from_iter(support.permissions().await?), [VIEW_CONTACTS]);

    Ok(())
}

#[laravel::test(app = without_password_check)]
async fn without_the_applications_password_check_a_held_role_keeps_its_permissions(
    app: Application,
) -> laravel::Result<()> {
    let ada = admin().await?;
    let (sales, bob) = held_by_bob().await?;

    app.put(format!("/admin/roles/{}", sales.id))
        .acting_as(&ada)
        .json(granting_contacts(Some("secret")))
        .await
        .assert_server_error();
    app.delete(format!("/admin/roles/{}", sales.id))
        .acting_as(&ada)
        .json(json!({ "current_password": "secret" }))
        .await
        .assert_server_error();

    assert!(!bob.has_permission(&VIEW_CONTACTS).await?);
    assert_eq!(
        Vec::from_iter(Role::find_or_fail(sales.id).await?.permissions().await?),
        Vec::<Permission>::new()
    );

    Ok(())
}

/// "Machines", which only the robot R2 holds, granting nothing yet.
async fn held_by_a_robot() -> laravel::Result<Role> {
    let machines = create!(Role { name: "Machines" }).await?;
    create!(Robot { name: "R2" }).await?.assign_role(&machines).await?;

    Ok(machines)
}

#[laravel::test(app = common::create)]
async fn a_role_only_another_kind_of_holder_holds_takes_the_password_too(app: Application) -> laravel::Result<()> {
    let ada = admin().await?;
    let machines = held_by_a_robot().await?;
    let granting = |password: Option<&str>| {
        json!({
            "name": "Machines",
            "permissions": ["crm.contacts.view"],
            "current_password": password,
        })
    };

    app.put(format!("/admin/roles/{}", machines.id))
        .acting_as(&ada)
        .json(granting(None))
        .await
        .assert_invalid_messages(&[("current_password", PASSWORD_REQUIRED)]);
    app.delete(format!("/admin/roles/{}", machines.id))
        .acting_as(&ada)
        .json(json!({}))
        .await
        .assert_invalid_messages(&[("current_password", PASSWORD_REQUIRED)]);
    assert_eq!(Vec::from_iter(machines.permissions().await?), Vec::<Permission>::new());

    app.put(format!("/admin/roles/{}", machines.id))
        .acting_as(&ada)
        .json(granting(Some("secret")))
        .await
        .assert_ok();
    assert_eq!(Vec::from_iter(machines.permissions().await?), [VIEW_CONTACTS]);

    Ok(())
}

#[laravel::test(app = without_other_holders)]
async fn a_kind_of_holder_the_application_did_not_name_does_not_count(app: Application) -> laravel::Result<()> {
    let ada = admin().await?;
    let machines = held_by_a_robot().await?;

    app.put(format!("/admin/roles/{}", machines.id))
        .acting_as(&ada)
        .json(json!({ "name": "Machines", "permissions": ["crm.contacts.view"] }))
        .await
        .assert_ok();
    assert_eq!(Vec::from_iter(machines.permissions().await?), [VIEW_CONTACTS]);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_same_permissions_in_another_order_need_no_password(app: Application) -> laravel::Result<()> {
    let ada = admin().await?;
    let (sales, _) = held_by_bob().await?;
    sales.grant(&VIEW_CONTACTS).await?;
    sales.grant(&MANAGE_ROLES).await?;

    app.put(format!("/admin/roles/{}", sales.id))
        .acting_as(&ada)
        .json(json!({ "name": "Sales", "permissions": ["admin.roles.manage", "crm.contacts.view"] }))
        .await
        .assert_ok();
    app.put(format!("/admin/roles/{}", sales.id))
        .acting_as(&ada)
        .json(json!({ "name": "Sales", "permissions": ["crm.contacts.view", "admin.roles.manage"] }))
        .await
        .assert_ok();

    assert_eq!(
        Vec::from_iter(sales.permissions().await?),
        [MANAGE_ROLES, VIEW_CONTACTS]
    );

    Ok(())
}

#[laravel::test(app = common::create)]
async fn saving_a_role_refuses_what_creating_one_refuses(app: Application) -> laravel::Result<()> {
    let ada = admin().await?;
    let sales = create!(Role { name: "Sales" }).await?;
    let invisible = INVISIBLE_CHARACTERS.replace(":attribute", "name");

    for (body, field, message) in [
        (json!({ "name": "Sales\u{202E}" }), "name", invisible.as_str()),
        (
            json!({ "name": "x".repeat(256) }),
            "name",
            "The name field must not be greater than 255 characters.",
        ),
        (json!({}), "name", "The name field is required."),
        (
            json!({ "name": "Sales", "permissions": ["crm.contacts.view", "crm.contacts.view"] }),
            "permissions",
            "The permissions field has a duplicate value.",
        ),
    ] {
        app.post("/admin/roles")
            .acting_as(&ada)
            .json(body.clone())
            .await
            .assert_invalid_messages(&[(field, message)]);
        app.put(format!("/admin/roles/{}", sales.id))
            .acting_as(&ada)
            .json(body)
            .await
            .assert_invalid_messages(&[(field, message)]);
    }

    Ok(())
}
