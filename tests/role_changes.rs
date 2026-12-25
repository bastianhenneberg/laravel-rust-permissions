mod common;

use common::{DELETE_CONTACTS, MANAGE_ROLES, User, VIEW_CONTACTS};
use laravel::db::{self, Values, col};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::validation::Sometimes;
use laravel::validation::{InvalidInput, Validate, invalid};
use laravel_rust_permissions::{
    Access, GRANT_EXCEEDS_OWN, HasPermissions, INVISIBLE_CHARACTERS, KEPT_FOR_SELF, NAME_TAKEN, Permission, Role,
    RoleChanges, RoleInput, SYSTEM_ROLE_LOCKED, TAKING_EXCEEDS_OWN, text,
};

fn input(name: &str, permissions: &[&str]) -> RoleInput {
    RoleInput {
        name: name.to_owned(),
        permissions: permissions.iter().map(|&name| name.to_owned()).collect(),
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
    assert_eq!(Vec::from_iter(sales.permissions().await?), [VIEW_CONTACTS]);

    // What the role already grants may stay, even when its editor lost it since.
    let mut cleaners = Role::create_as(&root().await?, input("Cleaners", &["crm.contacts.delete"])).await?;
    cleaners
        .update_as(&ada, input("Cleaning", &["crm.contacts.delete"]))
        .await?;
    assert_eq!(cleaners.name, "Cleaning");

    // A super admin holds everything.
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
        Vec::from_iter(cleaners.permissions().await?),
        [DELETE_CONTACTS, VIEW_CONTACTS]
    );
    assert_eq!(
        refusal(cleaners.clone().delete_as(&ada).await),
        [("permissions".to_owned(), TAKING_EXCEEDS_OWN.to_owned())]
    );
    assert!(Role::query().find(cleaners.id).await?.is_some());

    // What she holds herself she may take away.
    cleaners
        .update_as(&ada, input("Cleaners", &["crm.contacts.delete"]))
        .await?;
    assert_eq!(Vec::from_iter(cleaners.permissions().await?), [DELETE_CONTACTS]);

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
    assert_eq!(Vec::from_iter(sales.permissions().await?), [VIEW_CONTACTS]);

    sales.update_as(&ada, input("Sales", &[])).await?;
    assert_eq!(sales.name, "Sales");
    assert_eq!(Vec::from_iter(sales.permissions().await?), Vec::<Permission>::new());

    sales.clone().delete_as(&ada).await?;
    assert_eq!(Role::query().count().await?, 0);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_permission_no_module_declares_any_more_grants_nothing_and_blocks_nothing(
    _app: Application,
) -> laravel::Result<()> {
    let ada = User::named("Ada").await?;
    ada.give_permission(&VIEW_CONTACTS).await?;
    let mut sales = Role::create_as(&ada, input("Sales", &["crm.contacts.view"])).await?;
    let bob = User::named("Bob").await?;
    bob.assign_role(&sales).await?;
    db::table("role_permissions")
        .insert(Values::new().set("role_id", sales.id).set("permission", "crm.removed"))
        .await?;
    db::table("user_permissions")
        .insert(Values::new().set("user_id", bob.id).set("permission", "crm.removed"))
        .await?;

    assert_eq!(sales.permissions().await?, [VIEW_CONTACTS]);
    assert_eq!(Vec::from_iter(bob.permissions().await?), [VIEW_CONTACTS]);
    assert!(bob.direct_permissions().await?.is_empty());
    assert!(
        !bob.has_permission(&Permission::new("crm.removed", text!("Removed")))
            .await?
    );

    // The form for Bob's roles offers neither, under the role nor as his own.
    let access = json!(Access::of(Some(&bob), &common::catalog()).await?);
    assert_eq!(access["roles"][0]["permissions"], json!(["crm.contacts.view"]));
    assert_eq!(access["direct"], json!([]));

    // Ada doesn't hold it, which mustn't keep her from saving the role.
    sales.update_as(&ada, input("Sellers", &["crm.contacts.view"])).await?;
    assert_eq!(sales.name, "Sellers");
    // Saving clears it, so a module that declares the name again later doesn't find it granted.
    let stored: Vec<String> = db::table("role_permissions")
        .filter(col("role_id").eq(sales.id))
        .pluck("permission")
        .await?;
    assert_eq!(stored, ["crm.contacts.view"]);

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

#[laravel::test(app = common::create)]
async fn a_change_that_leaves_the_permissions_out_keeps_them(_app: Application) -> laravel::Result<()> {
    let ada = User::named("Ada").await?;
    ada.give_permission(&VIEW_CONTACTS).await?;
    let mut sales = Role::create_as(&ada, input("Sales", &["crm.contacts.view"])).await?;

    let renaming = RoleChanges {
        name: "Field sales".to_owned(),
        permissions: Sometimes::Missing,
    };
    sales.change_as(&ada, &renaming).await?;
    assert_eq!(sales.name, "Field sales");
    assert_eq!(sales.permissions().await?, [VIEW_CONTACTS]);

    let clearing = RoleChanges {
        name: "Field sales".to_owned(),
        permissions: Sometimes::Present(Vec::new()),
    };
    sales.change_as(&ada, &clearing).await?;
    assert_eq!(sales.permissions().await?, Vec::<Permission>::new());

    let mut administrator = create!(Role {
        name: "Administrator",
        is_system: true
    })
    .await?;
    assert_eq!(
        refusal(administrator.change_as(&ada, &renaming).await),
        [("role".to_owned(), SYSTEM_ROLE_LOCKED.to_owned())]
    );

    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_application_s_own_check_can_refuse_a_change(_app: Application) -> laravel::Result<()> {
    let root = root().await?;
    let mut sales = Role::create_as(&root, input("Sales", &["crm.contacts.view"])).await?;
    User::named("Bob").await?.assign_role(&sales).await?;
    let refusing = async |role: &Role| -> laravel::Result<()> {
        if db::table("user_roles")
            .filter(col("role_id").eq(role.id))
            .exists()
            .await?
        {
            invalid!(role => "Someone holds this role.");
        }
        Ok(())
    };

    let clearing = RoleChanges {
        name: "Field sales".to_owned(),
        permissions: Sometimes::Present(Vec::new()),
    };
    assert_eq!(
        refusal(sales.change_as_checking(&root, &clearing, refusing).await),
        [("role".to_owned(), "Someone holds this role.".to_owned())]
    );
    let stored = Role::find_or_fail(sales.id).await?;
    assert_eq!(stored.name, "Sales");
    assert_eq!(stored.permissions().await?, [VIEW_CONTACTS]);

    assert_eq!(
        refusal(stored.clone().delete_as_checking(&root, refusing).await),
        [("role".to_owned(), "Someone holds this role.".to_owned())]
    );
    assert!(Role::find(sales.id).await?.is_some());

    // Allowed, the change and the deletion go ahead.
    sales.change_as_checking(&root, &clearing, async |_| Ok(())).await?;
    assert_eq!(Role::find_or_fail(sales.id).await?.name, "Field sales");
    stored.delete_as_checking(&root, async |_| Ok(())).await?;
    assert!(Role::find(sales.id).await?.is_none());

    Ok(())
}

/// A server spawns what a tool does, which takes a future it can send between threads.
#[laravel::test(app = common::create)]
async fn a_change_with_a_check_of_its_own_can_be_spawned(_app: Application) -> laravel::Result<()> {
    fn spawnable(_: &impl Send) {}

    let root = root().await?;
    let mut sales = create!(Role { name: "Sales" }).await?;
    let renaming = RoleChanges {
        name: "Field sales".to_owned(),
        permissions: Sometimes::Missing,
    };
    let checked = async |role: &Role| -> laravel::Result<()> {
        db::table("user_roles")
            .filter(col("role_id").eq(role.id))
            .exists()
            .await?;
        Ok(())
    };

    let change = sales.change_as_checking(&root, &renaming, checked);
    spawnable(&change);
    change.await?;
    let deletion = Role::find_or_fail(sales.id).await?.delete_as_checking(&root, checked);
    spawnable(&deletion);
    deletion.await?;

    Ok(())
}
