mod common;

use common::{DELETE_CONTACTS, User, VIEW_CONTACTS};
use laravel::testing::prelude::*;
use laravel_rust_permissions::HasPermissions;

#[laravel::test(app = common::create)]
async fn a_guest_is_asked_to_sign_in(app: Application) {
    app.get("/contacts")
        .header("accept", "application/json")
        .await
        .assert_unauthorized();
}

#[laravel::test(app = common::create)]
async fn a_user_without_the_permission_is_forbidden(app: Application) -> laravel::Result<()> {
    let user = User::named("Ada").await?;

    app.get("/contacts").acting_as(&user).await.assert_forbidden();

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_user_with_the_permission_gets_through(app: Application) -> laravel::Result<()> {
    let user = User::named("Ada").await?;
    user.give_permission(&VIEW_CONTACTS).await?;

    app.get("/contacts")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_see("contacts");

    Ok(())
}

/// The guide says so: a permission is the user's, whatever token they call with.
#[laravel::test(app = common::create)]
async fn the_scopes_of_a_token_count_only_where_the_route_asks_for_them(app: Application) -> laravel::Result<()> {
    let user = User::named("Ada").await?;
    user.give_permission(&VIEW_CONTACTS).await?;

    app.get("/contacts")
        .acting_as(&user)
        .with_scopes(["invoices:read"])
        .await
        .assert_ok();
    app.get("/contacts/scoped")
        .acting_as(&user)
        .with_scopes(["invoices:read"])
        .await
        .assert_forbidden();
    app.get("/contacts/scoped")
        .acting_as(&user)
        .with_scopes(["contacts:read"])
        .await
        .assert_ok();
    // A session has every scope, and no scope stands in for the permission.
    app.get("/contacts/scoped").acting_as(&user).await.assert_ok();
    app.get("/contacts/scoped")
        .acting_as(&User::named("Bob").await?)
        .with_scopes(["contacts:read"])
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test(app = common::create)]
async fn any_needs_one_and_all_needs_every_permission(app: Application) -> laravel::Result<()> {
    let user = User::named("Ada").await?;
    user.give_permission(&DELETE_CONTACTS).await?;

    app.get("/contacts/either").acting_as(&user).await.assert_ok();
    app.get("/contacts/both").acting_as(&user).await.assert_forbidden();

    user.give_permission(&VIEW_CONTACTS).await?;

    app.get("/contacts/both").acting_as(&user).await.assert_ok();

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_super_admin_gets_through_everywhere(app: Application) -> laravel::Result<()> {
    let admin = laravel::model::create!(User {
        name: "Root",
        password: "secret",
        is_super_admin: true,
    })
    .await?;

    app.get("/contacts/both").acting_as(&admin).await.assert_ok();

    Ok(())
}

#[laravel::test(app = common::create)]
async fn without_any_permission_named_nobody_gets_through(app: Application) -> laravel::Result<()> {
    let ada = User::named("Ada").await?;
    ada.give_permission(&VIEW_CONTACTS).await?;
    let root = laravel::model::create!(User {
        name: "Root",
        password: "secret",
        is_super_admin: true,
    })
    .await?;

    for path in ["/nothing/either", "/nothing/all"] {
        app.get(path).acting_as(&ada).await.assert_server_error();
        app.get(path).acting_as(&root).await.assert_server_error();
        app.get(path).await.assert_server_error();
    }

    Ok(())
}
