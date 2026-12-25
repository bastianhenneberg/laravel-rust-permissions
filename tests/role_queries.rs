//! What saving a role costs: as many queries for a role that grants five permissions as for one that grants none, and
//! the role's row locked once. And what reading the roles of holders costs: the table of roles read at most once. Its
//! own file, as `db::listen` hears every query of the binary.

mod common;

use std::collections::BTreeSet;
use std::io::Write;
use std::sync::{Arc, Mutex, PoisonError};

use common::{DELETE_CONTACTS, MANAGE_ROLES, User, VIEW_CONTACTS};
use laravel::db;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::validation::Sometimes;
use laravel_rust_permissions::{
    Access, Catalog, HasPermissions, HolderTables, Permission, PermissionGroup, PermissionsServiceProvider, Role,
    RoleChanges, RoleInput, text,
};

const SALES: [Permission; 6] = [
    Permission::new("sales.leads.view", text!("View leads")),
    Permission::new("sales.leads.edit", text!("Edit leads")),
    Permission::new("sales.offers.view", text!("View offers")),
    Permission::new("sales.offers.edit", text!("Edit offers")),
    Permission::new("sales.orders.view", text!("View orders")),
    Permission::new("sales.orders.edit", text!("Edit orders")),
];

fn create() -> Application {
    common::configure_with(
        PermissionsServiceProvider::new::<User>(Catalog::new([
            PermissionGroup::new(text!("Sales"), &SALES),
            PermissionGroup::new(text!("Administration"), &[MANAGE_ROLES]),
        ]))
        .keep_for_self([MANAGE_ROLES]),
    )
    .create()
}

/// Every statement from now on, lowercased, with MySQL's quotes written as PostgreSQL writes them.
fn record_statements() -> Arc<Mutex<Vec<String>>> {
    let statements = Arc::new(Mutex::new(Vec::new()));
    let recorded = Arc::clone(&statements);
    db::listen(move |query| {
        let statement = query.sql.to_lowercase().replace('`', "\"");
        recorded.lock().unwrap_or_else(PoisonError::into_inner).push(statement);
    });

    statements
}

/// What the list of roles reads: what the one asking holds, the roles, and how many permissions each grants.
const BUDGET_ROLE_LIST: usize = 3;
/// What a role as JSON reads: what the one asking holds, the role, and what it grants.
const BUDGET_ROLE_SHOW: usize = 3;

fn taken(statements: &Mutex<Vec<String>>) -> Vec<String> {
    std::mem::take(&mut *statements.lock().unwrap_or_else(PoisonError::into_inner))
}

/// Ada may grant and take every permission, without being a super admin, whom nothing is checked for.
async fn ada() -> laravel::Result<User> {
    let ada = User::named("Ada").await?;
    ada.give_permission(&MANAGE_ROLES).await?;
    for permission in &SALES {
        ada.give_permission(permission).await?;
    }

    Ok(ada)
}

async fn role_granting(count: usize) -> laravel::Result<Role> {
    let role = create!(Role {
        name: format!("Grants {count}")
    })
    .await?;
    role.sync_permissions(&SALES[..count]).await?;

    Ok(role)
}

fn names(count: usize) -> Vec<String> {
    SALES[..count]
        .iter()
        .map(|permission| permission.name().to_owned())
        .collect()
}

fn changes(role: &Role, count: usize) -> RoleChanges {
    RoleChanges {
        name: role.name.clone(),
        permissions: Sometimes::Present(names(count)),
    }
}

fn input(role: &Role, count: usize) -> RoleInput {
    RoleInput {
        name: role.name.clone(),
        permissions: names(count),
    }
}

fn written(statements: &[String], table: &str) -> usize {
    statements
        .iter()
        .filter(|statement| statement.starts_with(&format!(r#"insert into "{table}""#)))
        .count()
}

/// How many statements read what someone holds. Saving reads what the person saving holds, and reads it again only
/// when what the role grants has changed.
fn reads_of_holdings(statements: &[String]) -> usize {
    statements
        .iter()
        .filter(|statement| statement.contains(r#"from "user_permissions""#))
        .count()
}

fn row_locks(statements: &[String]) -> usize {
    statements
        .iter()
        .filter(|statement| {
            statement.starts_with(r#"select "name" from "roles""#) && statement.ends_with(" for update")
        })
        .count()
}

#[laravel::test(app = create)]
async fn saving_a_role_unchanged_costs_as_much_however_many_permissions_it_grants(
    app: Application,
) -> laravel::Result<()> {
    let ada = ada().await?;
    let statements = record_statements();
    let mut costs = Vec::new();

    for count in [0, 5] {
        let mut role = role_granting(count).await?;
        taken(&statements);

        role.change_as(&ada, &changes(&role, count)).await?;
        let changed = taken(&statements);
        role.update_as(&ada, input(&role, count)).await?;
        let updated = taken(&statements);
        app.put(format!("/admin/roles/{}", role.id))
            .acting_as(&ada)
            .json(json!({ "name": role.name, "permissions": names(count) }))
            .await
            .assert_ok();
        let put = taken(&statements);

        for statements in [&changed, &updated, &put] {
            assert_eq!(written(statements, "role_permissions"), 0, "{statements:#?}");
            assert!(reads_of_holdings(statements) <= 1, "{statements:#?}");
        }
        costs.push((changed.len(), updated.len(), put.len()));
    }

    assert_eq!(costs[0], costs[1], "with no permission, then with five");

    Ok(())
}

#[laravel::test(app = create)]
async fn changing_what_a_role_grants_costs_as_much_however_many_permissions_it_grants(
    app: Application,
) -> laravel::Result<()> {
    let ada = ada().await?;
    let statements = record_statements();
    let mut costs = Vec::new();

    for count in [0, 5] {
        let mut role = role_granting(count).await?;
        taken(&statements);

        role.change_as(&ada, &changes(&role, count + 1)).await?;
        let added = taken(&statements);
        role.change_as(&ada, &changes(&role, count)).await?;
        let removed = taken(&statements);
        app.put(format!("/admin/roles/{}", role.id))
            .acting_as(&ada)
            .json(json!({ "name": role.name, "permissions": names(count + 1) }))
            .await
            .assert_ok();
        let put = taken(&statements);

        assert_eq!(written(&added, "role_permissions"), 1, "{added:#?}");
        assert_eq!(written(&put, "role_permissions"), 1, "{put:#?}");
        assert_eq!(
            BTreeSet::from_iter(role.permissions().await?),
            SALES[..=count].iter().copied().collect::<BTreeSet<_>>()
        );
        costs.push((added.len(), removed.len(), put.len()));
    }

    assert_eq!(costs[0], costs[1], "from no permission, then from five");

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_change_locks_the_role_s_row_once(app: Application) -> laravel::Result<()> {
    if !runs_on(
        db::default_connection()?.driver() != db::Driver::Sqlite,
        "databases with row locks",
    )? {
        return Ok(());
    }
    let ada = User::named("Ada").await?;
    ada.sync_permissions(&[MANAGE_ROLES, VIEW_CONTACTS, DELETE_CONTACTS])
        .await?;
    let contacts = |names: &[Permission]| names.iter().map(|permission| permission.name().to_owned()).collect();
    let mut role = Role::create_as(
        &ada,
        RoleInput {
            name: "Sales".into(),
            permissions: contacts(&[VIEW_CONTACTS]),
        },
    )
    .await?;
    let statements = record_statements();

    let both = RoleChanges {
        name: "Sales".into(),
        permissions: Sometimes::Present(contacts(&[VIEW_CONTACTS, DELETE_CONTACTS])),
    };
    role.change_as(&ada, &both).await?;
    assert_eq!(row_locks(&taken(&statements)), 1, "change_as");
    let one = RoleInput {
        name: "Sales".into(),
        permissions: contacts(&[VIEW_CONTACTS]),
    };
    role.update_as(&ada, one).await?;
    assert_eq!(row_locks(&taken(&statements)), 1, "update_as");
    app.put(format!("/admin/roles/{}", role.id))
        .acting_as(&ada)
        .json(json!({ "name": "Sales", "permissions": ["crm.contacts.view", "crm.contacts.delete"] }))
        .await
        .assert_ok();
    assert_eq!(row_locks(&taken(&statements)), 1, "PUT");
    app.delete(format!("/admin/roles/{}", role.id))
        .acting_as(&ada)
        .json(json!({}))
        .await
        .assert_no_content();
    assert_eq!(row_locks(&taken(&statements)), 1, "DELETE");

    let service = create!(Role { name: "Service" }).await?;
    taken(&statements);
    service.delete_as(&ada).await?;
    assert_eq!(row_locks(&taken(&statements)), 1, "delete_as");

    Ok(())
}

/// How many statements read the table of roles itself, not one of the tables that name roles.
fn reads_of_roles(statements: &[String]) -> usize {
    statements
        .iter()
        .map(|statement| statement.matches(r#"from "roles""#).count())
        .sum()
}

#[laravel::test(app = create)]
async fn the_roles_of_many_holders_cost_one_query_that_reads_no_role(_app: Application) -> laravel::Result<()> {
    let sales = role_granting(1).await?;
    let mut ids = Vec::new();
    for name in ["Ada", "Bob", "Cy"] {
        let user = User::named(name).await?;
        user.assign_role(&sales).await?;
        ids.push(user.id);
    }
    let statements = record_statements();

    let held = Role::ids_of_holders(HolderTables::USERS, &ids).await?;

    let read = taken(&statements);
    assert_eq!(read.len(), 1, "{read:#?}");
    assert_eq!(reads_of_roles(&read), 0, "{read:#?}");
    assert_eq!(held.len(), 3);
    assert!(held.values().all(|roles| roles == &[sales.id]));

    Ok(())
}

#[laravel::test(app = create)]
async fn the_form_of_a_user_s_access_reads_the_roles_once(_app: Application) -> laravel::Result<()> {
    let sales = role_granting(1).await?;
    let ada = User::named("Ada").await?;
    ada.assign_role(&sales).await?;
    let catalog = laravel::resolve::<Catalog>().await?;
    let statements = record_statements();

    let access = json!(Access::of(Some(&ada), &catalog).await?);
    let read_for_one = taken(&statements);
    let more = [role_granting(3).await?, role_granting(6).await?];
    ada.sync_roles(&[sales.clone(), more[0].clone(), more[1].clone()])
        .await?;
    ada.sync_permissions(&SALES[..4]).await?;
    taken(&statements);
    let grown = json!(Access::of(Some(&ada), &catalog).await?);
    let read_for_three = taken(&statements);

    for read in [&read_for_one, &read_for_three] {
        assert_eq!(reads_of_roles(read), 1, "{read:#?}");
        assert_eq!(read.len(), 4, "{read:#?}");
    }
    assert_eq!(access["assigned"], json!([sales.id]));
    assert_eq!(grown["assigned"].as_array().map(Vec::len), Some(3));

    Ok(())
}

#[laravel::test(app = create)]
async fn setting_someone_s_access_costs_as_much_however_many_roles_and_permissions(
    _app: Application,
) -> laravel::Result<()> {
    let one = [role_granting(1).await?];
    let three = [
        role_granting(2).await?,
        role_granting(3).await?,
        role_granting(6).await?,
    ];
    let bob = User::named("Bob").await?;
    let cy = User::named("Cy").await?;
    let statements = record_statements();

    bob.sync_access(&one, &SALES[..1]).await?;
    let for_one = taken(&statements);
    cy.sync_access(&three, &SALES).await?;
    let for_many = taken(&statements);
    cy.sync_access(&one, &SALES[..1]).await?;
    let back_to_one = taken(&statements);

    assert_eq!(for_one.len(), for_many.len(), "{for_one:#?}\n{for_many:#?}");
    assert_eq!(for_one.len(), back_to_one.len(), "{for_one:#?}\n{back_to_one:#?}");
    assert_eq!(cy.roles().await?.len(), 1);
    assert_eq!(cy.direct_permissions().await?.len(), 1);

    Ok(())
}

/// Roles named `names`, each granting `permissions` and held by a user of its own.
async fn held_roles(names: &[&str], permissions: &[Permission]) -> laravel::Result<()> {
    for name in names {
        let role = create!(Role { name: *name }).await?;
        role.sync_permissions(permissions).await?;
        User::named(&format!("Holder of {name}"))
            .await?
            .assign_role(&role)
            .await?;
    }

    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_list_of_roles_reads_as_often_for_four_roles_as_for_one(app: Application) -> laravel::Result<()> {
    let ada = User::named("Ada").await?;
    ada.give_permission(&MANAGE_ROLES).await?;
    held_roles(&["Sales"], &[VIEW_CONTACTS]).await?;
    let as_json = || {
        app.get("/admin/roles")
            .acting_as(&ada)
            .header("accept", "application/json")
    };
    let as_page = || app.get("/admin/roles").acting_as(&ada);
    as_json().await.assert_ok();
    let statements = record_statements();

    as_json().await.assert_ok();
    let json_for_one = taken(&statements);
    as_page().await.assert_ok();
    let page_for_one = taken(&statements);
    held_roles(&["Support", "Billing", "Audit"], &[VIEW_CONTACTS, DELETE_CONTACTS]).await?;
    taken(&statements);
    let four = as_json().await;
    let json_for_four = taken(&statements);
    as_page().await.assert_ok();
    let page_for_four = taken(&statements);

    assert_eq!(four.json().as_array().map(Vec::len), Some(4));
    assert_eq!(
        json_for_one.len(),
        json_for_four.len(),
        "{json_for_one:#?}\n{json_for_four:#?}"
    );
    assert_eq!(
        page_for_one.len(),
        page_for_four.len(),
        "{page_for_one:#?}\n{page_for_four:#?}"
    );
    assert_eq!(json_for_one.len(), BUDGET_ROLE_LIST, "{json_for_one:#?}");

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_role_as_json_reads_as_often_for_two_permissions_and_holders_as_for_one(
    app: Application,
) -> laravel::Result<()> {
    let ada = User::named("Ada").await?;
    ada.give_permission(&MANAGE_ROLES).await?;
    held_roles(&["Sales"], &[VIEW_CONTACTS]).await?;
    let sales = Role::query().filter(Role::name.eq("Sales")).first_or_fail().await?;
    let path = format!("/admin/roles/{}", sales.id);
    let shown = || app.get(&path).acting_as(&ada).header("accept", "application/json");
    shown().await.assert_ok();
    let statements = record_statements();

    shown().await.assert_ok();
    let for_one = taken(&statements);
    sales.sync_permissions(&[VIEW_CONTACTS, DELETE_CONTACTS]).await?;
    User::named("Second holder").await?.assign_role(&sales).await?;
    taken(&statements);
    let two = shown().await;
    let for_two = taken(&statements);

    assert_eq!(
        two.json()["permissions"].as_array().map(Vec::len),
        Some(2),
        "{}",
        two.json()
    );
    assert_eq!(for_one.len(), for_two.len(), "{for_one:#?}\n{for_two:#?}");
    assert_eq!(for_one.len(), BUDGET_ROLE_SHOW, "{for_one:#?}");

    Ok(())
}

/// `runs`, saying on stderr, past the test harness's capture, that the test was skipped when it doesn't: a run on a
/// database it doesn't apply to would otherwise pass it without anyone seeing that it checked nothing.
fn runs_on(runs: bool, needs: &str) -> laravel::Result<bool> {
    if !runs {
        let test = std::thread::current().name().unwrap_or("a test").to_owned();
        writeln!(std::io::stderr(), "skipped {test}: it runs on {needs} only")?;
    }

    Ok(runs)
}
