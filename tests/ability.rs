//! A permission is an ability of the framework's: `authorize` and `can` ask whether the user holds it.

mod common;

use common::{DELETE_CONTACTS, User, VIEW_CONTACTS};
use laravel::testing::prelude::*;
use laravel_rust_permissions::{HasPermissions, HeldPermission};

#[laravel::test(app = common::create)]
async fn authorize_lets_through_only_who_holds_the_permission(app: Application) -> laravel::Result<()> {
    let ada = User::named("Ada").await?;

    app.get("/contacts/authorized").await.assert_forbidden();
    app.get("/contacts/authorized").acting_as(&ada).await.assert_forbidden();

    ada.give_permission(&VIEW_CONTACTS).await?;

    app.get("/contacts/authorized")
        .acting_as(&ada)
        .await
        .assert_ok()
        .assert_see("authorized");

    Ok(())
}

#[laravel::test(app = common::create)]
async fn can_asks_the_holders_permissions(_app: Application) -> laravel::Result<()> {
    let ada = User::named("Ada").await?;
    ada.give_permission(&DELETE_CONTACTS).await?;

    assert!(ada.can(DELETE_CONTACTS, ()).await?);
    assert!(!ada.can(VIEW_CONTACTS, ()).await?);

    let root = laravel::model::create!(User {
        name: "Root",
        password: "secret",
        is_super_admin: true,
    })
    .await?;
    assert!(root.can(VIEW_CONTACTS, ()).await?);

    Ok(())
}

/// Nothing is ever of the type that tells a permission's ability apart, as with the framework's own markers: a match on
/// it needs no arm.
#[test]
fn nothing_is_of_the_marker_of_a_permission_s_ability() {
    let never: fn(HeldPermission) -> ! = |marker| match marker {};
    let _ = never;
}
