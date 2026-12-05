//! Who changes a role on the role routes: a user the provider knows the type of, never nobody.

mod common;

use common::{DELETE_CONTACTS, MANAGE_ROLES, User, VIEW_CONTACTS, catalog};
use laravel::testing::prelude::*;
use laravel_rust_permissions::{GRANT_EXCEEDS_OWN, HasPermissions, PermissionsServiceProvider, Role};

fn without_user_type() -> Application {
    common::configure_with(PermissionsServiceProvider::new(catalog())).create()
}

fn with_unguarded_routes() -> Application {
    common::configure()
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.prefix("/open").group(laravel_rust_permissions::routes);
            });
        })
        .create()
}

async fn managers() -> laravel::Result<Role> {
    let role = laravel::model::create!(Role { name: "Managers" }).await?;
    role.grant(&MANAGE_ROLES).await?;

    Ok(role)
}

#[laravel::test(app = without_user_type)]
async fn without_the_user_type_a_role_manager_cant_grant_themselves_more(app: Application) -> laravel::Result<()> {
    let managers = managers().await?;
    let ada = User::named("Ada").await?;
    ada.assign_role(&managers).await?;

    app.put(format!("/admin/roles/{}", managers.id))
        .header("accept", "application/json")
        .acting_as(&ada)
        .json(json!({
            "name": "Managers",
            "permissions": ["admin.roles.manage", "crm.contacts.view", "crm.contacts.delete"],
        }))
        .await
        .assert_server_error();

    assert_eq!(managers.permissions().await?, ["admin.roles.manage"]);
    assert!(!ada.has_permission(&DELETE_CONTACTS).await?);

    Ok(())
}

#[laravel::test(app = without_user_type)]
async fn without_the_user_type_no_role_is_created_or_deleted(app: Application) -> laravel::Result<()> {
    let managers = managers().await?;
    let ada = User::named("Ada").await?;
    ada.assign_role(&managers).await?;
    ada.give_permission(&VIEW_CONTACTS).await?;

    app.post("/admin/roles")
        .header("accept", "application/json")
        .acting_as(&ada)
        .json(json!({ "name": "Viewers", "permissions": ["crm.contacts.view"] }))
        .await
        .assert_server_error();
    app.delete(format!("/admin/roles/{}", managers.id))
        .header("accept", "application/json")
        .acting_as(&ada)
        .await
        .assert_server_error();

    assert_eq!(
        Role::query().order_by(Role::name).pluck(Role::name).await?,
        ["Managers"]
    );

    Ok(())
}

#[laravel::test(app = with_unguarded_routes)]
async fn a_guest_changes_no_role_even_where_the_app_forgot_to_guard_the_routes(
    app: Application,
) -> laravel::Result<()> {
    let managers = managers().await?;

    app.post("/open/roles")
        .header("accept", "application/json")
        .json(json!({ "name": "Everything", "permissions": ["crm.contacts.delete"] }))
        .await
        .assert_unauthorized();
    app.put(format!("/open/roles/{}", managers.id))
        .header("accept", "application/json")
        .json(json!({ "name": "Managers", "permissions": ["crm.contacts.delete"] }))
        .await
        .assert_unauthorized();
    app.delete(format!("/open/roles/{}", managers.id))
        .header("accept", "application/json")
        .await
        .assert_unauthorized();

    assert_eq!(
        Role::query().order_by(Role::name).pluck(Role::name).await?,
        ["Managers"]
    );
    assert_eq!(managers.permissions().await?, ["admin.roles.manage"]);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn with_the_user_type_a_role_manager_changes_what_they_hold(app: Application) -> laravel::Result<()> {
    let managers = managers().await?;
    let ada = User::named("Ada").await?;
    ada.assign_role(&managers).await?;
    ada.give_permission(&VIEW_CONTACTS).await?;

    app.put(format!("/admin/roles/{}", managers.id))
        .header("accept", "application/json")
        .acting_as(&ada)
        .json(json!({ "name": "Managers", "permissions": ["admin.roles.manage", "crm.contacts.view"] , "current_password": "secret" }))
        .await
        .assert_ok();
    app.put(format!("/admin/roles/{}", managers.id))
        .header("accept", "application/json")
        .acting_as(&ada)
        .json(json!({ "name": "Managers", "permissions": ["admin.roles.manage", "crm.contacts.delete"] , "current_password": "secret" }))
        .await
        .assert_invalid_messages(&[("permissions", GRANT_EXCEEDS_OWN)]);

    assert_eq!(
        managers.permissions().await?,
        ["admin.roles.manage", "crm.contacts.view"]
    );

    Ok(())
}
