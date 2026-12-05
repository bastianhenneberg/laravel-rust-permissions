//! Who changes a role on the role routes: a user of the type the provider is given, never a guest.

mod common;

use common::{MANAGE_ROLES, User, VIEW_CONTACTS};
use laravel::testing::prelude::*;
use laravel_rust_permissions::{
    Catalog, GRANT_EXCEEDS_OWN, HasPermissions, Permission, PermissionGroup, PermissionsServiceProvider, Role,
};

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
    assert_eq!(Vec::from_iter(managers.permissions().await?), [MANAGE_ROLES]);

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
        Vec::from_iter(managers.permissions().await?),
        [MANAGE_ROLES, VIEW_CONTACTS]
    );

    Ok(())
}

fn with_a_permission_declared_twice() -> Application {
    const SEE_CONTACTS: Permission = Permission::new("crm.contacts.view", "See contacts");

    common::configure_with(PermissionsServiceProvider::new::<User>(Catalog::new([
        PermissionGroup::new("CRM", &[VIEW_CONTACTS]),
        PermissionGroup::new("Contacts", &[SEE_CONTACTS]),
    ])))
    .create()
}

#[laravel::test(app = with_a_permission_declared_twice)]
#[should_panic(expected = "The permission `crm.contacts.view` is declared twice in the catalog.")]
async fn the_application_doesnt_start_with_a_permission_declared_twice(app: Application) {
    app.command("permissions:roles").await.assert_failed();
}
