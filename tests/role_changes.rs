mod common;

use common::{MANAGE_ROLES, User, VIEW_CONTACTS};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::validation::{InvalidInput, Validate};
use laravel_rust_permissions::{HasPermissions, KEPT_FOR_SELF, NAME_TAKEN, Role, RoleInput, SYSTEM_ROLE_LOCKED};

fn input(name: &str, permissions: &[&str]) -> RoleInput {
    RoleInput {
        name: name.to_owned(),
        permissions: Some(permissions.iter().map(|&name| name.to_owned()).collect()),
    }
}

fn refusal(result: laravel::Result<impl Sized>) -> Vec<(String, String)> {
    let Err(error) = result else {
        return Vec::new();
    };

    error
        .downcast_ref::<InvalidInput>()
        .into_iter()
        .flat_map(InvalidInput::errors)
        .flat_map(|(field, messages)| messages.iter().map(move |message| (field.clone(), message.clone())))
        .collect()
}

#[laravel::test(app = common::create)]
async fn roles_change_without_a_request(_app: Application) -> laravel::Result<()> {
    let ada = User::named("Ada").await?;

    let mut sales = Role::create_from(input("Sales", &["crm.contacts.view"])).await?;
    assert_eq!(sales.permissions().await?, ["crm.contacts.view"]);

    sales.update_as(&ada, input("Sales", &[])).await?;
    assert_eq!(sales.name, "Sales");
    assert_eq!(sales.permissions().await?, Vec::<String>::new());

    sales.clone().delete_as(&ada).await?;
    assert_eq!(Role::query().count().await?, 0);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_rules_of_the_form_hold_without_a_request(_app: Application) -> laravel::Result<()> {
    let ada = User::named("Ada").await?;
    let mut support = Role::create_from(input("Support", &[])).await?;
    Role::create_from(input("Sales", &[])).await?;

    assert!(input("", &[]).validate().await.is_err());
    assert_eq!(
        refusal(Role::create_from(input("Sales", &[])).await),
        [("name".to_owned(), NAME_TAKEN.to_owned())]
    );
    assert_eq!(
        refusal(support.update_as(&ada, input("Sales", &[])).await),
        [("name".to_owned(), NAME_TAKEN.to_owned())]
    );

    let administrator = create!(Role {
        name: "Administrator",
        is_system: true
    })
    .await?;
    assert_eq!(
        refusal(administrator.clone().update_as(&ada, input("Renamed", &[])).await),
        [("role".to_owned(), SYSTEM_ROLE_LOCKED.to_owned())]
    );
    assert_eq!(
        refusal(administrator.delete_as(&ada).await),
        [("role".to_owned(), SYSTEM_ROLE_LOCKED.to_owned())]
    );
    assert_eq!(Role::query().count().await?, 3);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn nobody_takes_a_kept_permission_from_themselves_without_a_request(_app: Application) -> laravel::Result<()> {
    let mut admins = Role::create_from(input("Admins", &["admin.roles.manage", "crm.contacts.view"])).await?;
    let ada = User::named("Ada").await?;
    ada.assign_role(&admins).await?;

    assert_eq!(
        refusal(admins.update_as(&ada, input("Renamed", &["crm.contacts.view"])).await),
        [("permissions".to_owned(), KEPT_FOR_SELF.to_owned())]
    );
    assert_eq!(
        refusal(admins.clone().delete_as(&ada).await),
        [("permissions".to_owned(), KEPT_FOR_SELF.to_owned())]
    );

    let admins = Role::find_or_fail(admins.id).await?;
    assert_eq!(admins.name, "Admins");
    assert!(ada.has_permission(&MANAGE_ROLES).await?);
    assert!(ada.has_permission(&VIEW_CONTACTS).await?);

    Ok(())
}
