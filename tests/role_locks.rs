//! Whether anyone holds a role is asked under a lock on the role's row, in the transaction that changes it: someone
//! given the role meanwhile waits for that lock, and one given it first is counted once that commits. Asked before the
//! transaction, a role given in between would change unconfirmed.
//!
//! All queries of a test run over one connection, so two requests can't race here: the tests record the SQL and
//! check the order of the statements instead. Its own file, as `db::listen` hears every query of the binary.

mod common;

use std::sync::{Arc, Mutex, PoisonError};

use common::{MANAGE_ROLES, User, VIEW_CONTACTS};
use laravel::db;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel_rust_permissions::{HasPermissions, Role};

/// Every statement from now on, lowercased.
fn record_statements() -> Arc<Mutex<Vec<String>>> {
    let statements = Arc::new(Mutex::new(Vec::new()));
    let recorded = Arc::clone(&statements);
    db::listen(move |query| {
        recorded
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(query.sql.to_lowercase());
    });

    statements
}

fn taken(statements: &Mutex<Vec<String>>) -> Vec<String> {
    std::mem::take(&mut *statements.lock().unwrap_or_else(PoisonError::into_inner))
}

/// Fails unless, in one transaction, the role's row is locked for update, then asked whether anyone holds the role,
/// then `writing` runs.
fn assert_held_asked_under_lock(statements: &[String], writing: &str) {
    let after = |from: usize, found: &dyn Fn(&str) -> bool| {
        statements[from..]
            .iter()
            .position(|statement| found(statement))
            .map(|at| from + at)
    };
    let begin = after(0, &|statement| statement == "begin");
    let lock = begin.and_then(|begin| {
        after(begin, &|statement| {
            statement.starts_with(r#"select "id" from "roles" where "id" = "#) && statement.ends_with(" for update")
        })
    });
    let held = lock.and_then(|lock| after(lock, &|statement| statement.contains(r#"from "user_roles""#)));
    let written = held.and_then(|held| after(held, &|statement| statement.starts_with(writing)));

    let committed_between = begin
        .zip(written)
        .map(|(begin, written)| statements[begin..written].iter().any(|statement| statement == "commit"));
    assert_eq!(
        committed_between,
        Some(false),
        "not asked whether the role is held under a lock, in the transaction that writes: {statements:#?}"
    );
}

async fn admin() -> laravel::Result<User> {
    let ada = User::named("Ada").await?;
    ada.give_permission(&MANAGE_ROLES).await?;
    ada.give_permission(&VIEW_CONTACTS).await?;

    Ok(ada)
}

#[laravel::test(app = common::create)]
async fn changing_a_role_asks_whether_anyone_holds_it_under_a_lock(app: Application) -> laravel::Result<()> {
    let ada = admin().await?;
    let support = create!(Role { name: "Support" }).await?;
    let statements = record_statements();

    app.put(format!("/admin/roles/{}", support.id))
        .acting_as(&ada)
        .json(json!({ "name": "Support", "permissions": ["crm.contacts.view"] }))
        .await
        .assert_ok();

    assert_held_asked_under_lock(&taken(&statements), r#"delete from "role_permissions""#);
    assert_eq!(support.permissions().await?, ["crm.contacts.view"]);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn deleting_a_role_asks_whether_anyone_holds_it_under_a_lock(app: Application) -> laravel::Result<()> {
    let ada = admin().await?;
    let support = create!(Role { name: "Support" }).await?;
    let statements = record_statements();

    app.delete(format!("/admin/roles/{}", support.id))
        .acting_as(&ada)
        .json(json!({}))
        .await
        .assert_no_content();

    assert_held_asked_under_lock(&taken(&statements), r#"delete from "roles""#);
    app.assert_model_missing(&support).await;

    Ok(())
}

#[laravel::test(app = common::create)]
async fn giving_roles_locks_them_before_the_holders_rows(_app: Application) -> laravel::Result<()> {
    let sales = create!(Role { name: "Sales" }).await?;
    let support = create!(Role { name: "Support" }).await?;
    let bob = User::named("Bob").await?;
    let statements = record_statements();

    bob.sync_roles(&[sales.clone(), support.clone()]).await?;

    let statements = taken(&statements);
    let position = |found: &dyn Fn(&str) -> bool| statements.iter().position(|statement| found(statement));
    let begin = position(&|statement| statement == "begin");
    let lock = position(&|statement| {
        statement.starts_with(r#"select "id" from "roles" where "id" in ("#) && statement.ends_with(" for share")
    });
    let cleared = position(&|statement| statement.starts_with(r#"delete from "user_roles""#));
    match (begin, lock, cleared) {
        (Some(begin), Some(lock), Some(cleared)) => assert!(begin < lock && lock < cleared, "{statements:#?}"),
        _ => panic!("roles given without a lock first: {statements:#?}"),
    }
    let held: Vec<i64> = bob.roles().await?.iter().map(|role| role.id).collect();
    assert_eq!(held, [sales.id, support.id]);

    Ok(())
}
