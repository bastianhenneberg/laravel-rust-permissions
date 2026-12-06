//! The console commands, which look after roles without any page.

mod common;

use common::{DELETE_CONTACTS, User, VIEW_CONTACTS};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel_rust_permissions::{HasPermissions, Role};

#[laravel::test(app = common::create)]
async fn a_role_is_created_listed_and_deleted(app: Application) -> laravel::Result<()> {
    app.command("permissions:create-role Sales crm.contacts.view crm.contacts.delete")
        .await
        .assert_successful()
        .assert_error_output_contains("Role `Sales` created.");
    let sales = Role::query().filter(Role::name.eq("Sales")).first_or_fail().await?;
    assert_eq!(
        Vec::from_iter(sales.permissions().await?),
        [DELETE_CONTACTS, VIEW_CONTACTS]
    );

    app.command("permissions:roles")
        .await
        .assert_successful()
        .assert_output_contains("Sales")
        .assert_output_contains("2");

    app.command("permissions:delete-role Sales")
        .await
        .assert_successful()
        .assert_error_output_contains("Role `Sales` deleted.");
    app.assert_model_missing(&sales).await;

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_taken_name_an_undeclared_permission_and_a_system_role_are_refused(app: Application) -> laravel::Result<()> {
    create!(Role { name: "Sales" }).await?;
    let administrator = create!(Role {
        name: "Administrator",
        is_system: true
    })
    .await?;

    app.command("permissions:create-role Sales").await.assert_failed();
    app.command("permissions:create-role 'Sales '").await.assert_failed();
    app.command("permissions:create-role 'S\u{0430}les'")
        .await
        .assert_failed();
    app.command("permissions:create-role Cleanup crm.contacts.burn")
        .await
        .assert_failed();
    assert_eq!(Role::query().count().await?, 2);

    app.command("permissions:delete-role Administrator")
        .await
        .assert_failed();
    app.command("permissions:delete-role Nobody").await.assert_failed();
    app.assert_model_exists(&administrator).await;

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_user_that_doesnt_exist_is_named(app: Application) -> laravel::Result<()> {
    create!(Role { name: "Sales" }).await?;

    for command in [
        "permissions:assign-role 999 Sales",
        "permissions:remove-role 999 Sales",
        "permissions:show 999",
    ] {
        app.command(command)
            .await
            .assert_failed()
            .assert_error_output_contains("No user has the id 999.");
    }

    Ok(())
}

async fn roles_of(user: &User) -> laravel::Result<Vec<String>> {
    Ok(user.roles().await?.into_iter().map(|role| role.name).collect())
}

#[laravel::test(app = common::create)]
async fn a_role_is_found_only_by_its_own_name(app: Application) -> laravel::Result<()> {
    let grace = User::named("Grace").await?;
    let sales = create!(Role { name: "Sales" }).await?;

    for name in ["sales", "SALES", "S\u{e1}les"] {
        app.command(&format!("permissions:assign-role {} '{name}'", grace.id))
            .await
            .assert_failed();
        app.command(&format!("permissions:delete-role '{name}'"))
            .await
            .assert_failed();
    }
    assert_eq!(roles_of(&grace).await?, Vec::<&str>::new());
    app.assert_model_exists(&sales).await;

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_user_is_given_a_role_shown_and_has_it_taken_again(app: Application) -> laravel::Result<()> {
    let grace = User::named("Grace").await?;
    let sales = create!(Role { name: "Sales" }).await?;
    sales.sync_permissions(&[VIEW_CONTACTS]).await?;
    grace.give_permission(&DELETE_CONTACTS).await?;

    app.command(&format!("permissions:assign-role {} Sales", grace.id))
        .await
        .assert_successful();
    assert_eq!(roles_of(&grace).await?, ["Sales"]);

    app.command(&format!("permissions:show {}", grace.id))
        .await
        .assert_successful()
        .assert_output_contains("Sales")
        .assert_output_contains("crm.contacts.delete, crm.contacts.view");

    app.command(&format!("permissions:remove-role {} Sales", grace.id))
        .await
        .assert_successful();
    assert_eq!(roles_of(&grace).await?, Vec::<&str>::new());

    Ok(())
}
