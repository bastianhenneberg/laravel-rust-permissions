mod common;

use common::{DELETE_CONTACTS, MANAGE_ROLES, ROBOT_TABLES, Robot, User, VIEW_CONTACTS};
use laravel::event::{self, Event};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::validation::InvalidInput;
use laravel_rust_permissions::events::{
    AccessChanged, DirectPermissionsChanged, RoleCreated, RoleDeleted, RoleUpdated, RolesChanged,
};
use laravel_rust_permissions::{HasPermissions, HolderTables, Permission, Role, RoleInput};

fn input(name: &str, permissions: &[Permission]) -> RoleInput {
    RoleInput {
        name: name.to_owned(),
        permissions: permissions
            .iter()
            .map(|permission| permission.name().to_owned())
            .collect(),
    }
}

/// Whether the change was refused as invalid, as the policy refuses what someone may not do.
fn refused(result: laravel::Result<impl Sized>) -> bool {
    result.is_err_and(|error| error.downcast_ref::<InvalidInput>().is_some())
}

/// Whether the listener's error undid the change.
fn undone(result: laravel::Result<impl Sized>) -> bool {
    result.is_err_and(|error| error.to_string().contains("the listener refuses"))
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
async fn a_role_tells_how_it_was_created_changed_and_deleted(_app: Application) -> laravel::Result<()> {
    let root = root().await?;
    let events = event::fake();

    let mut sales = Role::create_as(&root, input("Sales", &[VIEW_CONTACTS, DELETE_CONTACTS])).await?;
    sales.update_as(&root, input("Field sales", &[VIEW_CONTACTS])).await?;
    sales.update_as(&root, input("Field sales", &[VIEW_CONTACTS])).await?;
    let id = sales.id;
    sales.delete_as(&root).await?;

    let created = events.dispatched::<RoleCreated>();
    assert_eq!(created.len(), 1);
    assert_eq!(created[0].role_id, id);
    assert_eq!(created[0].role.name, "Sales");
    assert_eq!(created[0].role.permissions, [DELETE_CONTACTS, VIEW_CONTACTS]);

    let updated = events.dispatched::<RoleUpdated>();
    assert_eq!(updated.len(), 1, "saving the same again is no change");
    assert_eq!(updated[0].role_id, id);
    assert_eq!(updated[0].before.name, "Sales");
    assert_eq!(updated[0].before.permissions, [DELETE_CONTACTS, VIEW_CONTACTS]);
    assert_eq!(updated[0].after.name, "Field sales");
    assert_eq!(updated[0].after.permissions, [VIEW_CONTACTS]);

    let deleted = events.dispatched::<RoleDeleted>();
    assert_eq!(deleted.len(), 1);
    assert_eq!(deleted[0].role_id, id);
    assert_eq!(deleted[0].role.name, "Field sales");
    assert_eq!(deleted[0].role.permissions, [VIEW_CONTACTS]);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn granting_and_revoking_on_a_role_tell_each_real_change(_app: Application) -> laravel::Result<()> {
    let sales = create!(Role { name: "Sales" }).await?;
    let events = event::fake();

    sales.grant(&VIEW_CONTACTS).await?;
    sales.grant(&VIEW_CONTACTS).await?;
    sales.revoke(&DELETE_CONTACTS).await?;
    sales.sync_permissions(&[VIEW_CONTACTS, DELETE_CONTACTS]).await?;
    sales.sync_permissions(&[DELETE_CONTACTS, VIEW_CONTACTS]).await?;
    sales.revoke(&VIEW_CONTACTS).await?;

    let changes: Vec<(Vec<Permission>, Vec<Permission>)> = events
        .dispatched::<RoleUpdated>()
        .into_iter()
        .map(|event| (event.before.permissions.clone(), event.after.permissions.clone()))
        .collect();
    assert_eq!(
        changes,
        [
            (vec![], vec![VIEW_CONTACTS]),
            (vec![VIEW_CONTACTS], vec![DELETE_CONTACTS, VIEW_CONTACTS]),
            (vec![DELETE_CONTACTS, VIEW_CONTACTS], vec![DELETE_CONTACTS]),
        ]
    );

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_holder_tells_each_real_change_of_its_roles(_app: Application) -> laravel::Result<()> {
    let ada = User::named("Ada").await?;
    let robot = create!(Robot { name: "R2" }).await?;
    let sales = create!(Role { name: "Sales" }).await?;
    let support = create!(Role { name: "Support" }).await?;
    let events = event::fake();

    ada.assign_role(&sales).await?;
    ada.assign_role(&sales).await?;
    ada.sync_roles(&[support.clone(), sales.clone()]).await?;
    ada.sync_roles(&[sales.clone(), support.clone()]).await?;
    ada.remove_role(&sales).await?;
    ada.remove_role(&sales).await?;
    robot.assign_role(&support).await?;

    let changes: Vec<(HolderTables, i64, Vec<String>, Vec<String>)> = events
        .dispatched::<RolesChanged>()
        .into_iter()
        .map(|event| (event.holder, event.holder_id, event.before.clone(), event.after.clone()))
        .collect();
    let names = |names: &[&str]| names.iter().map(|&name| name.to_owned()).collect::<Vec<_>>();
    assert_eq!(
        changes,
        [
            (HolderTables::USERS, ada.id, names(&[]), names(&["Sales"])),
            (
                HolderTables::USERS,
                ada.id,
                names(&["Sales"]),
                names(&["Sales", "Support"])
            ),
            (
                HolderTables::USERS,
                ada.id,
                names(&["Sales", "Support"]),
                names(&["Support"])
            ),
            (ROBOT_TABLES, robot.id, names(&[]), names(&["Support"])),
        ]
    );

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_holder_tells_each_real_change_of_its_direct_permissions(_app: Application) -> laravel::Result<()> {
    let ada = User::named("Ada").await?;
    let events = event::fake();

    ada.give_permission(&VIEW_CONTACTS).await?;
    ada.give_permission(&VIEW_CONTACTS).await?;
    ada.sync_permissions(&[MANAGE_ROLES, VIEW_CONTACTS]).await?;
    ada.sync_permissions(&[VIEW_CONTACTS, MANAGE_ROLES]).await?;
    ada.revoke_permission(&VIEW_CONTACTS).await?;
    ada.revoke_permission(&VIEW_CONTACTS).await?;

    let changes: Vec<(i64, Vec<Permission>, Vec<Permission>)> = events
        .dispatched::<DirectPermissionsChanged>()
        .into_iter()
        .map(|event| (event.holder_id, event.before.clone(), event.after.clone()))
        .collect();
    assert_eq!(
        changes,
        [
            (ada.id, vec![], vec![VIEW_CONTACTS]),
            (ada.id, vec![VIEW_CONTACTS], vec![MANAGE_ROLES, VIEW_CONTACTS]),
            (ada.id, vec![MANAGE_ROLES, VIEW_CONTACTS], vec![MANAGE_ROLES]),
        ]
    );

    Ok(())
}

/// A holder's roles before and after, then its direct permissions before and after, as an event of its access tells.
type AccessChange = (
    HolderTables,
    i64,
    Vec<String>,
    Vec<String>,
    Vec<Permission>,
    Vec<Permission>,
);

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(|&name| name.to_owned()).collect()
}

#[laravel::test(app = common::create)]
async fn setting_roles_and_permissions_together_tells_one_change_with_both(_app: Application) -> laravel::Result<()> {
    let ada = User::named("Ada").await?;
    let robot = create!(Robot { name: "R2" }).await?;
    let sales = create!(Role { name: "Sales" }).await?;
    let support = create!(Role { name: "Support" }).await?;
    let events = event::fake();

    ada.sync_access(std::slice::from_ref(&sales), &[VIEW_CONTACTS]).await?;
    ada.sync_access(std::slice::from_ref(&sales), &[VIEW_CONTACTS]).await?;
    ada.sync_access(&[support.clone(), sales.clone()], &[VIEW_CONTACTS])
        .await?;
    ada.sync_access(&[sales.clone(), support.clone()], &[MANAGE_ROLES, VIEW_CONTACTS])
        .await?;
    ada.sync_access(&[], &[]).await?;
    robot.sync_access(std::slice::from_ref(&support), &[]).await?;

    let changes: Vec<AccessChange> = events
        .dispatched::<AccessChanged>()
        .into_iter()
        .map(|event| {
            (
                event.holder,
                event.holder_id,
                event.roles_before.clone(),
                event.roles_after.clone(),
                event.permissions_before.clone(),
                event.permissions_after.clone(),
            )
        })
        .collect();
    let users = HolderTables::USERS;
    let both = || names(&["Sales", "Support"]);
    assert_eq!(
        changes,
        [
            (
                users,
                ada.id,
                names(&[]),
                names(&["Sales"]),
                vec![],
                vec![VIEW_CONTACTS]
            ),
            (
                users,
                ada.id,
                names(&["Sales"]),
                both(),
                vec![VIEW_CONTACTS],
                vec![VIEW_CONTACTS]
            ),
            (
                users,
                ada.id,
                both(),
                both(),
                vec![VIEW_CONTACTS],
                vec![MANAGE_ROLES, VIEW_CONTACTS]
            ),
            (
                users,
                ada.id,
                both(),
                names(&[]),
                vec![MANAGE_ROLES, VIEW_CONTACTS],
                vec![]
            ),
            (ROBOT_TABLES, robot.id, names(&[]), names(&["Support"]), vec![], vec![]),
        ]
    );
    events.assert_not_dispatched::<RolesChanged>();
    events.assert_not_dispatched::<DirectPermissionsChanged>();

    Ok(())
}

/// What `sync_access` saves an application from: the two syncs, in one transaction too, tell two changes.
#[laravel::test(app = common::create)]
async fn setting_roles_then_permissions_tells_two_changes(_app: Application) -> laravel::Result<()> {
    let ada = User::named("Ada").await?;
    let sales = create!(Role { name: "Sales" }).await?;
    let events = event::fake();

    Box::pin(laravel::db::transaction(async |_| {
        ada.sync_roles(std::slice::from_ref(&sales)).await?;
        ada.sync_permissions(&[VIEW_CONTACTS]).await
    }))
    .await?;

    events.assert_dispatched_times::<RolesChanged>(1);
    events.assert_dispatched_times::<DirectPermissionsChanged>(1);
    events.assert_not_dispatched::<AccessChanged>();

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_refused_change_tells_nothing(_app: Application) -> laravel::Result<()> {
    let ada = User::named("Ada").await?;
    ada.give_permission(&MANAGE_ROLES).await?;
    let root = root().await?;
    let admins = Role::create_as(&root, input("Admins", &[MANAGE_ROLES, DELETE_CONTACTS])).await?;
    let events = event::fake();

    assert!(refused(
        Role::create_as(&ada, input("Deleters", &[DELETE_CONTACTS])).await
    ));
    assert!(refused(admins.clone().delete_as(&ada).await));

    events.assert_nothing_dispatched();

    Ok(())
}

fn refusing_roles() -> Application {
    common::configure()
        .with_events(|events, _| {
            events.listen_at_dispatch(async |_: Event<RolesChanged>| -> laravel::Result<()> {
                Err(laravel::abort_with(500, "the listener refuses"))
            });
            events.listen_at_dispatch(async |_: Event<RoleCreated>| -> laravel::Result<()> {
                Err(laravel::abort_with(500, "the listener refuses"))
            });
            events.listen_at_dispatch(async |_: Event<AccessChanged>| -> laravel::Result<()> {
                Err(laravel::abort_with(500, "the listener refuses"))
            });
        })
        .create()
}

#[laravel::test(app = refusing_roles)]
async fn a_listener_in_the_transaction_that_fails_undoes_the_change(_app: Application) -> laravel::Result<()> {
    let ada = User::named("Ada").await?;
    let sales = create!(Role { name: "Sales" }).await?;

    assert!(undone(ada.assign_role(&sales).await));
    assert!(ada.roles().await?.is_empty());

    assert!(undone(
        ada.sync_access(std::slice::from_ref(&sales), &[VIEW_CONTACTS]).await
    ));
    assert!(ada.roles().await?.is_empty());
    assert!(ada.direct_permissions().await?.is_empty());

    assert!(undone(
        Role::create_as(&root().await?, input("Support", &[VIEW_CONTACTS])).await
    ));
    assert_eq!(Role::query().count().await?, 1);

    Ok(())
}

/// The name an event tells is the one the role has when it changes, also for a copy loaded before someone renamed it.
#[laravel::test(app = common::create)]
async fn an_event_tells_the_name_the_role_has_when_it_changes(_app: Application) -> laravel::Result<()> {
    let root = root().await?;
    let mut sales = Role::create_as(&root, input("Sales", &[VIEW_CONTACTS])).await?;
    let mut loaded_before = Role::find_or_fail(sales.id).await?;
    let deleted_later = Role::find_or_fail(sales.id).await?;
    sales.update_as(&root, input("Field sales", &[VIEW_CONTACTS])).await?;
    let events = event::fake();

    loaded_before.update_as(&root, input("Field sales", &[])).await?;
    deleted_later.delete_as(&root).await?;

    let updated = events.dispatched::<RoleUpdated>();
    assert_eq!(updated.len(), 1);
    assert_eq!(updated[0].before.name, "Field sales");
    let deleted = events.dispatched::<RoleDeleted>();
    assert_eq!(deleted.len(), 1);
    assert_eq!(deleted[0].role.name, "Field sales");

    Ok(())
}
