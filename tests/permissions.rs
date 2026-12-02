mod common;

use common::User;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel_rust_permissions::{HasPermissions, Permission, Role};

const VIEW_CONTACTS: Permission = Permission::new("crm.contacts.view", "View contacts");
const DELETE_CONTACTS: Permission = Permission::new("crm.contacts.delete", "Delete contacts");

#[laravel::test(app = common::create)]
async fn a_user_without_roles_holds_no_permission(_app: Application) -> laravel::Result<()> {
    let user = User::named("Ada").await?;

    assert!(!user.has_permission(&VIEW_CONTACTS).await?);
    assert!(user.permissions().await?.is_empty());

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_role_passes_its_permissions_to_its_users(_app: Application) -> laravel::Result<()> {
    let user = User::named("Ada").await?;
    let sales = create!(Role { name: "Sales" }).await?;
    sales.grant(&VIEW_CONTACTS).await?;

    user.assign_role(&sales).await?;

    assert!(user.has_permission(&VIEW_CONTACTS).await?);
    assert!(!user.has_permission(&DELETE_CONTACTS).await?);
    assert_eq!(user.roles().await?.len(), 1);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn revoking_from_the_role_takes_the_permission_from_every_user(_app: Application) -> laravel::Result<()> {
    let user = User::named("Ada").await?;
    let sales = create!(Role { name: "Sales" }).await?;
    sales.grant(&VIEW_CONTACTS).await?;
    user.assign_role(&sales).await?;

    sales.revoke(&VIEW_CONTACTS).await?;

    assert!(!user.has_permission(&VIEW_CONTACTS).await?);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn removing_the_role_takes_its_permissions_away(_app: Application) -> laravel::Result<()> {
    let user = User::named("Ada").await?;
    let sales = create!(Role { name: "Sales" }).await?;
    sales.grant(&VIEW_CONTACTS).await?;
    user.assign_role(&sales).await?;

    user.remove_role(&sales).await?;

    assert!(!user.has_permission(&VIEW_CONTACTS).await?);
    assert!(user.roles().await?.is_empty());

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_permission_can_be_given_directly(_app: Application) -> laravel::Result<()> {
    let user = User::named("Ada").await?;
    let other = User::named("Grace").await?;

    user.give_permission(&DELETE_CONTACTS).await?;

    assert!(user.has_permission(&DELETE_CONTACTS).await?);
    assert!(!other.has_permission(&DELETE_CONTACTS).await?);

    user.revoke_permission(&DELETE_CONTACTS).await?;

    assert!(!user.has_permission(&DELETE_CONTACTS).await?);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn granting_twice_keeps_a_single_entry(_app: Application) -> laravel::Result<()> {
    let user = User::named("Ada").await?;
    let sales = create!(Role { name: "Sales" }).await?;

    sales.grant(&VIEW_CONTACTS).await?;
    sales.grant(&VIEW_CONTACTS).await?;
    user.assign_role(&sales).await?;
    user.assign_role(&sales).await?;
    user.give_permission(&VIEW_CONTACTS).await?;

    assert_eq!(sales.permissions().await?, ["crm.contacts.view"]);
    assert_eq!(user.roles().await?.len(), 1);
    assert_eq!(user.permissions().await?.len(), 1);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_super_admin_holds_every_permission(_app: Application) -> laravel::Result<()> {
    let admin = create!(User {
        name: "Root",
        is_super_admin: true
    })
    .await?;

    assert!(admin.has_permission(&DELETE_CONTACTS).await?);

    Ok(())
}
