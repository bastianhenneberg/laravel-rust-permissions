//! Changing what people may do through a role takes the password of whoever changes it.

mod common;

use common::{MANAGE_ROLES, User, VIEW_CONTACTS, WRONG_PASSWORD, catalog};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel_rust_permissions::{HasPermissions, PASSWORD_REQUIRED, PermissionsServiceProvider, Role};

fn without_password_check() -> Application {
    common::configure_with(PermissionsServiceProvider::new(catalog()).keep_for_self::<User>([MANAGE_ROLES])).create()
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
    assert_eq!(sales.permissions().await?, Vec::<String>::new());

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
    assert_eq!(sales.permissions().await?, ["crm.contacts.view"]);

    app.delete(format!("/admin/roles/{}", sales.id))
        .acting_as(&ada)
        .json(json!({ "current_password": "secret" }))
        .await
        .assert_no_content();
    app.assert_model_missing(&sales).await;
    assert!(!bob.has_permission(&VIEW_CONTACTS).await?);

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
        Role::find_or_fail(sales.id).await?.permissions().await?,
        Vec::<String>::new()
    );

    Ok(())
}
