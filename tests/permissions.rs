mod common;

use common::{DELETE_CONTACTS, MANAGE_ROLES, ROBOT_TABLES, Robot, User, VIEW_CONTACTS};
use laravel::db;
use laravel::model::create;
use laravel::testing::prelude::*;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use laravel_rust_permissions::{
    HasPermissions, HolderTables, Permission, Role, forget_permissions_of, held_beyond, may_change,
    read_permissions_of, text,
};
use std::collections::{BTreeSet, HashSet};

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
async fn a_direct_permission_outlives_a_role_that_grants_it_too(_app: Application) -> laravel::Result<()> {
    let admin = create!(User {
        name: "Root",
        password: "secret",
        is_super_admin: true
    })
    .await?;
    let ada = User::named("Ada").await?;
    let robot = create!(Robot { name: "R2" }).await?;
    let sales = create!(Role { name: "Sales" }).await?;
    sales.grant(&VIEW_CONTACTS).await?;
    ada.give_permission(&VIEW_CONTACTS).await?;

    ada.sync_access(std::slice::from_ref(&sales), &[VIEW_CONTACTS]).await?;
    ada.sync_access(&[], &[VIEW_CONTACTS]).await?;
    assert_eq!(Vec::from_iter(ada.permissions().await?), [VIEW_CONTACTS]);

    ada.sync_roles(std::slice::from_ref(&sales)).await?;
    ada.remove_role(&sales).await?;
    assert_eq!(Vec::from_iter(ada.permissions().await?), [VIEW_CONTACTS]);

    ada.assign_role(&sales).await?;
    robot
        .sync_access(std::slice::from_ref(&sales), &[VIEW_CONTACTS])
        .await?;
    sales.delete_as(&admin).await?;
    assert!(ada.roles().await?.is_empty());
    assert_eq!(Vec::from_iter(ada.direct_permissions().await?), [VIEW_CONTACTS]);
    assert_eq!(Vec::from_iter(robot.direct_permissions().await?), [VIEW_CONTACTS]);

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

    assert_eq!(Vec::from_iter(sales.permissions().await?), [VIEW_CONTACTS]);
    assert_eq!(user.roles().await?.len(), 1);
    assert_eq!(user.permissions().await?.len(), 1);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_super_admin_holds_every_permission(_app: Application) -> laravel::Result<()> {
    let admin = create!(User {
        name: "Root",
        password: "secret",
        is_super_admin: true
    })
    .await?;

    assert!(admin.has_permission(&DELETE_CONTACTS).await?);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_change_within_the_request_is_seen_right_away(_app: Application) -> laravel::Result<()> {
    let user = User::named("Ada").await?;
    let sales = create!(Role { name: "Sales" }).await?;
    user.assign_role(&sales).await?;

    assert!(!user.has_permission(&VIEW_CONTACTS).await?);

    sales.grant(&VIEW_CONTACTS).await?;
    assert!(user.has_permission(&VIEW_CONTACTS).await?);

    user.remove_role(&sales).await?;
    assert!(!user.has_permission(&VIEW_CONTACTS).await?);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn syncing_replaces_exactly(_app: Application) -> laravel::Result<()> {
    let user = User::named("Ada").await?;
    let sales = create!(Role { name: "Sales" }).await?;
    let support = create!(Role { name: "Support" }).await?;
    sales.grant(&VIEW_CONTACTS).await?;

    sales.sync_permissions(&[DELETE_CONTACTS]).await?;
    user.sync_roles(&[sales.clone(), support.clone()]).await?;
    user.sync_roles(&[support.clone(), support]).await?;
    user.sync_permissions(&[VIEW_CONTACTS, VIEW_CONTACTS]).await?;

    assert_eq!(Vec::from_iter(sales.permissions().await?), [DELETE_CONTACTS]);
    assert_eq!(user.roles().await?.len(), 1);
    assert_eq!(Vec::from_iter(user.permissions().await?), [VIEW_CONTACTS]);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn has_all_needs_every_permission(_app: Application) -> laravel::Result<()> {
    let user = User::named("Ada").await?;
    user.give_permission(&VIEW_CONTACTS).await?;

    assert!(user.has_any_permission(&[VIEW_CONTACTS, DELETE_CONTACTS]).await?);
    assert!(!user.has_all_permissions(&[VIEW_CONTACTS, DELETE_CONTACTS]).await?);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_roles_of_many_users_come_by_user_and_sorted(_app: Application) -> laravel::Result<()> {
    let ada = User::named("Ada").await?;
    let bob = User::named("Bob").await?;
    let nobody = User::named("Nobody").await?;
    let support = create!(Role { name: "Support" }).await?;
    let admins = create!(Role { name: "Admins" }).await?;
    ada.assign_role(&support).await?;
    ada.assign_role(&admins).await?;
    bob.assign_role(&support).await?;

    let roles = Role::of_holders(HolderTables::USERS, &[ada.id, bob.id, nobody.id]).await?;
    let names = |id: i64| roles[&id].iter().map(|role| role.name.as_str()).collect::<Vec<_>>();

    assert_eq!(names(ada.id), ["Admins", "Support"]);
    assert_eq!(names(bob.id), ["Support"]);
    assert!(!roles.contains_key(&nobody.id));

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_system_role_holds_the_whole_catalog_without_entries_of_its_own(_app: Application) -> laravel::Result<()> {
    let administrator = create!(Role {
        name: "Administrator",
        is_system: true
    })
    .await?;
    let sales = create!(Role { name: "Sales" }).await?;
    sales.grant(&VIEW_CONTACTS).await?;
    let ada = User::named("Ada").await?;
    let bob = User::named("Bob").await?;

    ada.assign_role(&administrator).await?;
    bob.assign_role(&sales).await?;

    assert_eq!(
        administrator.permissions().await?,
        [MANAGE_ROLES, DELETE_CONTACTS, VIEW_CONTACTS]
    );
    assert!(
        ada.has_all_permissions(&[VIEW_CONTACTS, DELETE_CONTACTS, MANAGE_ROLES])
            .await?
    );
    assert_eq!(
        Vec::from_iter(ada.permissions().await?),
        [MANAGE_ROLES, DELETE_CONTACTS, VIEW_CONTACTS]
    );
    assert!(!bob.has_permission(&DELETE_CONTACTS).await?);

    ada.remove_role(&administrator).await?;

    assert!(!ada.has_permission(&VIEW_CONTACTS).await?);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn what_someone_holds_beyond_you_stands_in_the_way_of_changing_them(_app: Application) -> laravel::Result<()> {
    let ada = User::named("Ada").await?;
    ada.give_permission(&VIEW_CONTACTS).await?;
    let bob = User::named("Bob").await?;
    let sales = create!(Role { name: "Sales" }).await?;
    sales.grant(&VIEW_CONTACTS).await?;
    sales.grant(&DELETE_CONTACTS).await?;
    bob.assign_role(&sales).await?;
    let cy = User::named("Cy").await?;
    cy.give_permission(&MANAGE_ROLES).await?;
    let root = create!(User {
        name: "Root",
        password: "secret",
        is_super_admin: true
    })
    .await?;

    assert_eq!(held_beyond(&ada, &bob).await?, [DELETE_CONTACTS]);
    assert!(!may_change(&ada, &bob).await?);
    // No more permissions than Ada, but another one, stands in the way as well.
    assert_eq!(held_beyond(&ada, &cy).await?, [MANAGE_ROLES]);
    assert!(!may_change(&ada, &cy).await?);

    assert_eq!(held_beyond(&bob, &ada).await?, []);
    assert!(may_change(&bob, &ada).await?);
    assert_eq!(held_beyond(&ada, &ada).await?, []);
    assert_eq!(held_beyond(&root, &bob).await?, []);
    assert!(may_change(&root, &bob).await?);
    // Only a super admin changes one, whatever else anyone holds.
    assert!(!may_change(&bob, &root).await?);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_permissions_of_many_are_read_at_once(_app: Application) -> laravel::Result<()> {
    let administrator = create!(Role {
        name: "Administrator",
        is_system: true
    })
    .await?;
    let sales = create!(Role { name: "Sales" }).await?;
    sales.grant(&VIEW_CONTACTS).await?;
    let ada = User::named("Ada").await?;
    ada.give_permission(&MANAGE_ROLES).await?;
    let bob = User::named("Bob").await?;
    bob.assign_role(&sales).await?;
    bob.give_permission(&DELETE_CONTACTS).await?;
    let cy = User::named("Cy").await?;
    cy.assign_role(&administrator).await?;
    let dee = User::named("Dee").await?;
    let queries = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&queries);
    laravel::db::listen(move |_| {
        counter.fetch_add(1, Ordering::SeqCst);
    });

    read_permissions_of(HolderTables::USERS, &[ada.id, bob.id, cy.id, dee.id, ada.id]).await?;
    assert_eq!(queries.swap(0, Ordering::SeqCst), 1);

    let mut held = Vec::new();
    for user in [&ada, &bob, &cy, &dee] {
        held.push(Vec::from_iter(user.permissions().await?));
    }
    assert!(!may_change(&ada, &bob).await?);
    assert!(may_change(&cy, &bob).await?);
    read_permissions_of(HolderTables::USERS, &[bob.id]).await?;
    assert_eq!(queries.load(Ordering::SeqCst), 0);
    assert_eq!(
        held,
        [
            vec![MANAGE_ROLES],
            vec![DELETE_CONTACTS, VIEW_CONTACTS],
            vec![MANAGE_ROLES, DELETE_CONTACTS, VIEW_CONTACTS],
            vec![],
        ]
    );

    Ok(())
}

#[laravel::test(app = common::create)]
async fn another_kind_of_holder_keeps_its_own_roles_and_permissions(_app: Application) -> laravel::Result<()> {
    let sales = create!(Role { name: "Sales" }).await?;
    sales.grant(&VIEW_CONTACTS).await?;
    let ada = User::named("Ada").await?;
    ada.give_permission(&MANAGE_ROLES).await?;
    let robot = create!(Robot {
        id: ada.id,
        name: "Importer"
    })
    .await?;
    assert!(robot.permissions().await?.is_empty());

    robot.assign_role(&sales).await?;
    robot.assign_role(&sales).await?;
    robot.give_permission(&DELETE_CONTACTS).await?;

    assert_eq!(
        Vec::from_iter(robot.permissions().await?),
        [DELETE_CONTACTS, VIEW_CONTACTS]
    );
    assert_eq!(Vec::from_iter(ada.permissions().await?), [MANAGE_ROLES]);
    assert_eq!(Vec::from_iter(robot.direct_permissions().await?), [DELETE_CONTACTS]);
    assert_eq!(laravel::db::table("robot_roles").count().await?, 1);
    assert_eq!(laravel::db::table("user_roles").count().await?, 0);
    assert_eq!(
        Role::of_holders(ROBOT_TABLES, &[robot.id]).await?[&robot.id]
            .iter()
            .map(|role| role.name.as_str())
            .collect::<Vec<_>>(),
        ["Sales"]
    );
    assert!(Role::of_holders(HolderTables::USERS, &[ada.id]).await?.is_empty());
    assert_eq!(held_beyond(&ada, &robot).await?, [VIEW_CONTACTS, DELETE_CONTACTS]);

    robot.sync_roles(&[]).await?;
    robot.sync_permissions(&[VIEW_CONTACTS]).await?;
    read_permissions_of(ROBOT_TABLES, &[robot.id]).await?;
    assert_eq!(Vec::from_iter(robot.permissions().await?), [VIEW_CONTACTS]);
    robot.revoke_permission(&VIEW_CONTACTS).await?;
    assert!(!robot.has_permission(&VIEW_CONTACTS).await?);
    assert!(ada.has_permission(&MANAGE_ROLES).await?);

    Ok(())
}

#[test]
fn two_permissions_with_one_name_are_one_whatever_their_labels() {
    let labeled = Permission::new("crm.contacts.view", text!("View contacts"));
    let relabeled = Permission::new("crm.contacts.view", text!("See contacts"));

    assert_eq!(labeled, relabeled);
    assert_eq!(labeled.cmp(&relabeled), std::cmp::Ordering::Equal);
    assert_eq!(BTreeSet::from([labeled, relabeled]).len(), 1);
    assert_eq!(HashSet::from([labeled, relabeled]).len(), 1);
    assert_ne!(labeled, Permission::new("crm.contacts.delete", text!("View contacts")));
}

/// As another request does it, which this one doesn't hear of.
async fn given_elsewhere(user: &User) -> laravel::Result<()> {
    db::table("user_permissions")
        .insert(db::values! { user_id: user.id, permission: VIEW_CONTACTS.name() })
        .await?;

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_holder_s_permissions_are_read_again_once_forgotten(_app: Application) -> laravel::Result<()> {
    let ada = User::named("Ada").await?;
    let bob = User::named("Bob").await?;
    assert!(!ada.has_permission(&VIEW_CONTACTS).await?);
    assert!(!bob.has_permission(&VIEW_CONTACTS).await?);
    given_elsewhere(&ada).await?;
    given_elsewhere(&bob).await?;
    assert!(!ada.has_permission(&VIEW_CONTACTS).await?, "remembered for the request");

    forget_permissions_of(&ada).await;

    assert!(ada.has_permission(&VIEW_CONTACTS).await?);
    assert!(!bob.has_permission(&VIEW_CONTACTS).await?, "only Ada's are forgotten");

    Ok(())
}
