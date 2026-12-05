mod common;

use common::{MANAGE_ROLES, User, VIEW_CONTACTS};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::validation::{InvalidInput, Validate};
use laravel_rust_permissions::{
    GRANT_EXCEEDS_OWN, HasPermissions, INVISIBLE_CHARACTERS, KEPT_FOR_SELF, NAME_TAKEN, Role, RoleInput,
    SYSTEM_ROLE_LOCKED, TAKING_EXCEEDS_OWN,
};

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

async fn root() -> laravel::Result<User> {
    create!(User {
        name: "Root",
        password: "secret",
        is_super_admin: true
    })
    .await
}

#[laravel::test(app = common::create)]
async fn nobody_grants_a_role_more_than_they_hold(_app: Application) -> laravel::Result<()> {
    let ada = User::named("Ada").await?;
    ada.give_permission(&VIEW_CONTACTS).await?;
    let mut sales = Role::create_as(&ada, input("Sales", &["crm.contacts.view"])).await?;

    assert_eq!(
        refusal(Role::create_as(&ada, input("Cleaners", &["crm.contacts.delete"])).await),
        [("permissions".to_owned(), GRANT_EXCEEDS_OWN.to_owned())]
    );
    assert_eq!(
        refusal(
            sales
                .update_as(&ada, input("Sales", &["crm.contacts.view", "crm.contacts.delete"]))
                .await
        ),
        [("permissions".to_owned(), GRANT_EXCEEDS_OWN.to_owned())]
    );
    assert_eq!(sales.permissions().await?, ["crm.contacts.view"]);

    // What the role already grants may stay, even when its editor lost it since...
    let mut cleaners = Role::create_as(&root().await?, input("Cleaners", &["crm.contacts.delete"])).await?;
    cleaners
        .update_as(&ada, input("Cleaning", &["crm.contacts.delete"]))
        .await?;
    assert_eq!(cleaners.name, "Cleaning");

    // A super admin holds everything...
    Role::create_as(
        &root().await?,
        input("Everything", &["crm.contacts.delete", "admin.roles.manage"]),
    )
    .await?;

    Ok(())
}

#[laravel::test(app = common::create)]
async fn nobody_takes_from_a_role_what_they_dont_hold(_app: Application) -> laravel::Result<()> {
    let ada = User::named("Ada").await?;
    ada.give_permission(&VIEW_CONTACTS).await?;
    let mut cleaners = Role::create_as(
        &root().await?,
        input("Cleaners", &["crm.contacts.delete", "crm.contacts.view"]),
    )
    .await?;

    assert_eq!(
        refusal(
            cleaners
                .update_as(&ada, input("Cleaners", &["crm.contacts.view"]))
                .await
        ),
        [("permissions".to_owned(), TAKING_EXCEEDS_OWN.to_owned())]
    );
    assert_eq!(
        cleaners.permissions().await?,
        ["crm.contacts.delete", "crm.contacts.view"]
    );
    assert_eq!(
        refusal(cleaners.clone().delete_as(&ada).await),
        [("permissions".to_owned(), TAKING_EXCEEDS_OWN.to_owned())]
    );
    assert!(Role::query().find(cleaners.id).await?.is_some());

    // What she holds herself she may take away...
    cleaners
        .update_as(&ada, input("Cleaners", &["crm.contacts.delete"]))
        .await?;
    assert_eq!(cleaners.permissions().await?, ["crm.contacts.delete"]);

    // ...and a super admin anything.
    cleaners.delete_as(&root().await?).await?;
    assert_eq!(Role::query().count().await?, 0);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn roles_change_without_a_request(_app: Application) -> laravel::Result<()> {
    let ada = User::named("Ada").await?;
    ada.give_permission(&VIEW_CONTACTS).await?;

    let mut sales = Role::create_as(&ada, input("Sales", &["crm.contacts.view"])).await?;
    assert_eq!(sales.permissions().await?, ["crm.contacts.view"]);

    sales.update_as(&ada, input("Sales", &[])).await?;
    assert_eq!(sales.name, "Sales");
    assert_eq!(sales.permissions().await?, Vec::<String>::new());

    sales.clone().delete_as(&ada).await?;
    assert_eq!(Role::query().count().await?, 0);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_name_that_looks_like_another_is_taken(_app: Application) -> laravel::Result<()> {
    let ada = User::named("Ada").await?;
    let mut support = Role::create_as(&ada, input("Support", &[])).await?;
    Role::create_as(&ada, input("Admin", &[])).await?;
    Role::create_as(&ada, input("Sales Team", &[])).await?;
    let taken = [("name".to_owned(), NAME_TAKEN.to_owned())];

    // A Cyrillic "А", a Ukrainian "і", a zero width joiner, "rn" for "m", and spaces a page doesn't show: at either
    // end, a Braille blank, an ideographic space, two between words.
    for look_alike in [
        "\u{0410}dmin",
        "Adm\u{0456}n",
        "Ad\u{200D}min",
        "Adrnin",
        "Admin ",
        " Admin",
        "Admin\u{2800}",
        "Admin\u{3000}",
        "Sales  Team",
        "Sales\u{00A0}Team",
    ] {
        assert_eq!(refusal(Role::create_as(&ada, input(look_alike, &[])).await), taken);
        assert_eq!(refusal(support.update_as(&ada, input(look_alike, &[])).await), taken);
    }

    Role::create_as(&ada, input("admin", &[])).await?;
    Role::create_as(&ada, input("Admins", &[])).await?;
    Role::create_as(&ada, input("SalesTeam", &[])).await?;
    support.update_as(&ada, input("Support", &[])).await?;
    assert_eq!(Role::query().count().await?, 6);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_rules_of_the_form_hold_without_a_request(_app: Application) -> laravel::Result<()> {
    let ada = User::named("Ada").await?;
    let mut support = Role::create_as(&ada, input("Support", &[])).await?;
    Role::create_as(&ada, input("Sales", &[])).await?;

    assert!(input("", &[]).validate().await.is_err());
    assert_eq!(
        refusal(
            input("Sales\u{202E}", &[])
                .validate()
                .await
                .map_err(laravel::Error::from)
        ),
        [("name".to_owned(), INVISIBLE_CHARACTERS.replace(":attribute", "name"))]
    );
    assert_eq!(
        refusal(Role::create_as(&ada, input("Sales", &[])).await),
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
    let ada = User::named("Ada").await?;
    let mut admins = Role::create_as(
        &root().await?,
        input("Admins", &["admin.roles.manage", "crm.contacts.view"]),
    )
    .await?;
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
