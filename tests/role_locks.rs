//! Whether anyone holds a role is asked under a lock on the role's row, in the transaction that changes it: someone
//! given the role meanwhile waits for that lock, and one given it first is counted once that commits. Asked before the
//! transaction, a role given in between would change unconfirmed.
//!
//! All queries of a test run over one connection, so two requests can't race here: the tests record the SQL and
//! check the order of the statements instead. Its own file, as `db::listen` hears every query of the binary.
//!
//! MySQL locks the same rows as PostgreSQL, so the statements are compared in PostgreSQL's words. SQLite writes one
//! transaction at a time and locks no rows: the tests of row locks have nothing to check there.

mod common;

use std::io::Write;
use std::sync::{Arc, Mutex, PoisonError};

use common::{DELETE_CONTACTS, MANAGE_ROLES, ROBOT_TABLES, User, VIEW_CONTACTS, catalog};
use laravel::db::{self, Driver, col};
use laravel::hash::Password;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::validation::{InvalidInput, Sometimes};
use laravel_rust_permissions::{
    HasPermissions, PasswordConfirmation, Permission, PermissionsServiceProvider, Role, RoleChanges, RoleInput,
    UNKNOWN_ROLE, ensure_may_grant, ensure_may_grant_to,
};

/// Every statement from now on, lowercased, with MySQL's quotes and shared lock written as PostgreSQL writes them, as
/// the application runs it.
fn record_statements() -> Arc<Mutex<Vec<String>>> {
    let statements = Arc::new(Mutex::new(Vec::new()));
    let recorded = Arc::clone(&statements);
    db::listen(move |query| {
        let statement = as_the_application_runs_it(
            query
                .sql
                .to_lowercase()
                .replace('`', "\"")
                .replace(" lock in share mode", " for share"),
        );
        recorded.lock().unwrap_or_else(PoisonError::into_inner).push(statement);
    });

    statements
}

/// The statement as the application runs it. A test runs in a transaction of its own, so each transaction of the
/// package is a savepoint in it, one level deeper than in the application: the first is the application's own
/// `begin`, `commit` or `rollback`.
fn as_the_application_runs_it(statement: String) -> String {
    let level = |rest: &str| rest.strip_prefix("laravel_savepoint_")?.parse::<u32>().ok();
    let (verb, rest) = if let Some(rest) = statement.strip_prefix("release savepoint ") {
        ("release savepoint", rest)
    } else if let Some(rest) = statement.strip_prefix("rollback to savepoint ") {
        ("rollback to savepoint", rest)
    } else if let Some(rest) = statement.strip_prefix("savepoint ") {
        ("savepoint", rest)
    } else {
        return statement;
    };
    match (verb, level(rest)) {
        ("savepoint", Some(1)) => "begin".to_owned(),
        ("release savepoint", Some(1)) => "commit".to_owned(),
        ("rollback to savepoint", Some(1)) => "rollback".to_owned(),
        (verb, Some(level)) => format!("{verb} laravel_savepoint_{}", level - 1),
        (_, None) => statement,
    }
}

fn driver() -> laravel::Result<Driver> {
    Ok(db::default_connection()?.driver())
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
            statement.starts_with(r#"select "name" from "roles" where "id" = "#) && statement.ends_with(" for update")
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

/// Fails unless, in one transaction, the role names are locked, then read, then `writing` runs. Only PostgreSQL has a
/// lock for them; elsewhere they are read in the transaction that writes.
fn assert_names_read_under_lock(statements: &[String], writing: &str, driver: Driver) {
    let after = |from: usize, found: &dyn Fn(&str) -> bool| {
        statements[from..]
            .iter()
            .position(|statement| found(statement))
            .map(|at| from + at)
    };
    let begin = after(0, &|statement| statement == "begin");
    let lock = match driver {
        Driver::Postgres => begin.and_then(|begin| {
            after(begin, &|statement| {
                statement.starts_with("select pg_advisory_xact_lock(")
            })
        }),
        _ => begin,
    };
    let read = lock.and_then(|lock| {
        after(lock, &|statement| {
            statement.starts_with(r#"select "roles"."name" from "roles""#)
        })
    });
    let written = read.and_then(|read| after(read, &|statement| statement.starts_with(writing)));

    let committed_between = begin
        .zip(written)
        .map(|(begin, written)| statements[begin..written].iter().any(|statement| statement == "commit"));
    assert_eq!(
        committed_between,
        Some(false),
        "the role names not read under a lock, in the transaction that writes: {statements:#?}"
    );
}

async fn root() -> laravel::Result<User> {
    create!(User {
        name: "Root",
        password: "secret",
        is_super_admin: true
    })
    .await
}

async fn admin() -> laravel::Result<User> {
    let ada = User::named("Ada").await?;
    ada.give_permission(&MANAGE_ROLES).await?;
    ada.give_permission(&VIEW_CONTACTS).await?;

    Ok(ada)
}

#[laravel::test(app = common::create)]
async fn changing_a_role_asks_whether_anyone_holds_it_under_a_lock(app: Application) -> laravel::Result<()> {
    if !runs_on(driver()? != Driver::Sqlite, "databases with row locks")? {
        return Ok(());
    }
    let ada = admin().await?;
    let support = create!(Role { name: "Support" }).await?;
    let statements = record_statements();

    app.put(format!("/admin/roles/{}", support.id))
        .acting_as(&ada)
        .json(json!({ "name": "Support", "permissions": ["crm.contacts.view"] }))
        .await
        .assert_ok();

    assert_held_asked_under_lock(&taken(&statements), r#"delete from "role_permissions""#);
    assert_eq!(Vec::from_iter(support.permissions().await?), [VIEW_CONTACTS]);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn deleting_a_role_asks_whether_anyone_holds_it_under_a_lock(app: Application) -> laravel::Result<()> {
    if !runs_on(driver()? != Driver::Sqlite, "databases with row locks")? {
        return Ok(());
    }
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

/// Whether people hold the role, as an application may ask before a change it allows only for a role nobody holds.
async fn held_by_people(role: &Role) -> laravel::Result<bool> {
    db::table("user_roles")
        .filter(col("role_id").eq(role.id))
        .exists()
        .await
}

#[laravel::test(app = common::create)]
async fn the_application_s_own_check_runs_under_the_lock_of_the_role_s_row(_app: Application) -> laravel::Result<()> {
    if !runs_on(driver()? != Driver::Sqlite, "databases with row locks")? {
        return Ok(());
    }
    let root = root().await?;
    let mut sales = create!(Role { name: "Sales" }).await?;
    let support = create!(Role { name: "Support" }).await?;

    let statements = record_statements();
    let renaming = RoleChanges {
        name: "Sales team".into(),
        permissions: Sometimes::Missing,
    };
    sales
        .change_as_checking(&root, &renaming, async |role| {
            held_by_people(role).await?;
            Ok(())
        })
        .await?;
    assert_held_asked_under_lock(&taken(&statements), r#"update "roles""#);

    let statements = record_statements();
    support
        .delete_as_checking(&root, async |role| {
            held_by_people(role).await?;
            Ok(())
        })
        .await?;
    assert_held_asked_under_lock(&taken(&statements), r#"delete from "roles""#);

    Ok(())
}

/// Two roles deleted at the same moment, through each of which the person deleting them holds a
/// [kept permission](laravel_rust_permissions::PermissionsServiceProvider::keep_for_self): each would leave it through
/// the other. On PostgreSQL the deletions take turns under the lock that saving roles takes, so the second sees what
/// the first took.
#[laravel::test(app = common::create)]
async fn deleting_a_role_takes_the_lock_of_role_changes(app: Application) -> laravel::Result<()> {
    if !runs_on(driver()? == Driver::Postgres, "Postgres")? {
        return Ok(());
    }
    let ada = admin().await?;
    let support = create!(Role { name: "Support" }).await?;
    let statements = record_statements();

    app.delete(format!("/admin/roles/{}", support.id))
        .acting_as(&ada)
        .json(json!({}))
        .await
        .assert_no_content();

    let statements = taken(&statements);
    let begin = statements.iter().position(|statement| statement == "begin");
    let lock = statements
        .iter()
        .position(|statement| statement.starts_with("select pg_advisory_xact_lock("));
    let deleted = statements
        .iter()
        .position(|statement| statement.starts_with(r#"delete from "roles""#));
    let commit = statements.iter().position(|statement| statement == "commit");
    assert!(
        matches!((begin, lock, deleted, commit), (Some(begin), Some(lock), Some(deleted), Some(commit))
            if begin < lock && lock < deleted && deleted < commit),
        "the role not deleted under the lock of role changes: {statements:#?}"
    );

    Ok(())
}

/// Changing or deleting a role from the application's own code locks its row before the lock of role changes, in the
/// order the routes take them: two that took them the other way round would wait on each other until PostgreSQL ends
/// one of them as a deadlock.
#[laravel::test(app = common::create)]
async fn the_role_s_row_is_locked_before_the_lock_of_role_changes(_app: Application) -> laravel::Result<()> {
    if !runs_on(driver()? == Driver::Postgres, "Postgres")? {
        return Ok(());
    }
    let root = root().await?;
    let mut sales = create!(Role { name: "Sales" }).await?;
    let support = create!(Role { name: "Support" }).await?;
    let row_before_lock = |statements: &[String]| {
        let row = statements
            .iter()
            .position(|statement| statement.contains(r#"from "roles""#) && statement.ends_with("for update"));
        let lock = statements
            .iter()
            .position(|statement| statement.starts_with("select pg_advisory_xact_lock("));
        matches!((row, lock), (Some(row), Some(lock)) if row < lock)
    };

    let statements = record_statements();
    sales
        .update_as(
            &root,
            RoleInput {
                name: "Sales team".into(),
                permissions: Vec::new(),
            },
        )
        .await?;
    let changed = taken(&statements);
    assert!(row_before_lock(&changed), "{changed:#?}");

    let statements = record_statements();
    support.delete_as(&root).await?;
    let deleted = taken(&statements);
    assert!(row_before_lock(&deleted), "{deleted:#?}");

    Ok(())
}

/// Changing or deleting a role from the application's own code reads what it grants under the lock of its row, as the
/// routes do: read before, a permission someone gave the role meanwhile would be taken away again by someone who
/// doesn't hold it, unchecked.
#[laravel::test(app = common::create)]
async fn what_a_role_grants_is_read_under_the_lock_of_its_row(_app: Application) -> laravel::Result<()> {
    let driver = driver()?;
    let root = root().await?;
    let mut sales = create!(Role { name: "Sales" }).await?;
    let mut service = create!(Role { name: "Service" }).await?;
    let support = create!(Role { name: "Support" }).await?;

    let statements = record_statements();
    sales
        .update_as(
            &root,
            RoleInput {
                name: "Sales team".into(),
                permissions: Vec::new(),
            },
        )
        .await?;
    let updated = taken(&statements);
    assert_granted_read_under_lock(&updated, r#"update "roles""#, driver);

    let statements = record_statements();
    service
        .change_as(
            &root,
            &RoleChanges {
                name: "Service team".into(),
                permissions: Sometimes::Missing,
            },
        )
        .await?;
    let changed = taken(&statements);
    assert_granted_read_under_lock(&changed, r#"update "roles""#, driver);

    let statements = record_statements();
    support.delete_as(&root).await?;
    let deleted = taken(&statements);
    assert_granted_read_under_lock(&deleted, r#"delete from "roles""#, driver);

    Ok(())
}

/// Fails unless what the role grants is first read after its row was locked, in the transaction that then runs
/// `writing`. The lock reads the role's name and ends in `for update` where the database knows it; SQLite locks no
/// rows.
fn assert_granted_read_under_lock(statements: &[String], writing: &str, driver: Driver) {
    let read = statements
        .iter()
        .position(|statement| statement.starts_with("select") && statement.contains(r#"from "role_permissions""#));
    let begin = read.and_then(|read| statements[..read].iter().rposition(|statement| statement == "begin"));
    let locked = begin.zip(read).is_some_and(|(begin, read)| {
        statements[begin..read].iter().any(|statement| {
            statement.starts_with(r#"select "name" from "roles" where "id" = "#)
                && (driver == Driver::Sqlite || statement.ends_with(" for update"))
        })
    });
    let written = read.and_then(|read| {
        statements[read..]
            .iter()
            .position(|statement| statement.starts_with(writing))
            .map(|at| read + at)
    });
    let committed_between = begin
        .zip(written)
        .map(|(begin, written)| statements[begin..written].iter().any(|statement| statement == "commit"));

    assert!(
        locked && committed_between == Some(false),
        "what the role grants not read under the lock of its row, in the transaction that writes: {statements:#?}"
    );
}

/// How many statements read what roles store.
fn reads_of_role_permissions(statements: &[String]) -> usize {
    statements
        .iter()
        .filter(|statement| statement.starts_with("select") && statement.contains(r#"from "role_permissions""#))
        .count()
}

/// Deleting a role reads what it stores once, the switched-off permissions with the rest.
#[laravel::test(app = common::create)]
async fn deleting_a_role_reads_what_it_stores_once(_app: Application) -> laravel::Result<()> {
    let root = root().await?;
    let sales = create!(Role { name: "Sales" }).await?;

    let statements = record_statements();
    sales.delete_as(&root).await?;
    let deleted = taken(&statements);

    assert_eq!(reads_of_role_permissions(&deleted), 1, "{deleted:#?}");

    Ok(())
}

/// The role's form reads what it stores once, the switched-off permissions with the rest.
#[cfg(feature = "ui")]
#[laravel::test(app = common::create)]
async fn the_form_reads_what_a_role_stores_once(app: Application) -> laravel::Result<()> {
    let root = root().await?;
    let sales = create!(Role { name: "Sales" }).await?;

    let statements = record_statements();
    app.get(format!("/admin/roles/{}/edit", sales.id))
        .acting_as(&root)
        .await
        .assert_ok();
    let shown = taken(&statements);

    assert_eq!(reads_of_role_permissions(&shown), 1, "{shown:#?}");

    Ok(())
}

#[laravel::test(app = common::create)]
async fn giving_roles_locks_them_before_the_holders_rows(_app: Application) -> laravel::Result<()> {
    if !runs_on(driver()? != Driver::Sqlite, "databases with row locks")? {
        return Ok(());
    }
    let sales = create!(Role { name: "Sales" }).await?;
    let support = create!(Role { name: "Support" }).await?;
    let bob = User::named("Bob").await?;
    let statements = record_statements();

    bob.sync_roles(&[sales.clone(), support.clone()]).await?;

    let statements = taken(&statements);
    let position = |found: &dyn Fn(&str) -> bool| statements.iter().position(|statement| found(statement));
    let begin = position(&|statement| statement == "begin");
    let lock = position(&|statement| {
        statement.starts_with(r#"select "is_system" from "roles" where "id" in ("#) && statement.ends_with(" for share")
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

// `assign_role` holds the role's row before the holder, the order every change that gives roles keeps: two of them
// never each hold what the other waits for.
#[laravel::test(app = common::create)]
async fn assigning_a_role_locks_it_before_the_holder(_app: Application) -> laravel::Result<()> {
    if !runs_on(driver()? != Driver::Sqlite, "databases with row locks")? {
        return Ok(());
    }
    let sales = create!(Role { name: "Sales" }).await?;
    let bob = User::named("Bob").await?;
    let statements = record_statements();

    bob.assign_role(&sales).await?;

    let statements = taken(&statements);
    let position = |found: &dyn Fn(&str) -> bool| statements.iter().position(|statement| found(statement));
    let begin = position(&|statement| statement == "begin");
    let role = position(&|statement| {
        statement.starts_with(r#"select "is_system" from "roles" where "id" in ("#) && statement.ends_with(" for share")
    });
    let holder = position(&|statement| {
        statement.contains("pg_advisory_xact_lock(")
            || statement.starts_with(r#"select "id" from "users" where "id" = "#) && statement.ends_with(" for update")
    });
    let given = position(&|statement| statement.contains(r#"into "user_roles""#));
    match (begin, role, holder, given) {
        (Some(begin), Some(role), Some(holder), Some(given)) => {
            assert!(begin < role && role < holder && holder < given, "{statements:#?}");
        }
        _ => panic!("a role given without locking it and the holder first: {statements:#?}"),
    }

    Ok(())
}

// `sync_access` keeps the same order: the roles' rows, then the holder, then what it writes.
#[laravel::test(app = common::create)]
async fn setting_access_locks_the_roles_before_the_holder(_app: Application) -> laravel::Result<()> {
    if !runs_on(driver()? != Driver::Sqlite, "databases with row locks")? {
        return Ok(());
    }
    let sales = create!(Role { name: "Sales" }).await?;
    let bob = User::named("Bob").await?;
    let statements = record_statements();

    bob.sync_access(std::slice::from_ref(&sales), &[VIEW_CONTACTS]).await?;

    let statements = taken(&statements);
    let position = |found: &dyn Fn(&str) -> bool| statements.iter().position(|statement| found(statement));
    let begin = position(&|statement| statement == "begin");
    let role = position(&|statement| {
        statement.starts_with(r#"select "is_system" from "roles" where "id" in ("#) && statement.ends_with(" for share")
    });
    let holder = position(&|statement| {
        statement.contains("pg_advisory_xact_lock(")
            || statement.starts_with(r#"select "id" from "users" where "id" = "#) && statement.ends_with(" for update")
    });
    let cleared = position(&|statement| statement.starts_with(r#"delete from "user_roles""#));
    match (begin, role, holder, cleared) {
        (Some(begin), Some(role), Some(holder), Some(cleared)) => {
            assert!(begin < role && role < holder && holder < cleared, "{statements:#?}");
        }
        _ => panic!("access set without locking the roles and the holder first: {statements:#?}"),
    }

    Ok(())
}

#[laravel::test(app = common::create)]
async fn checking_what_roles_grant_holds_them_until_they_are_given(_app: Application) -> laravel::Result<()> {
    if !runs_on(driver()? != Driver::Sqlite, "databases with row locks")? {
        return Ok(());
    }
    let ada = admin().await?;
    let sales = create!(Role { name: "Sales" }).await?;
    sales.grant(&VIEW_CONTACTS).await?;
    let statements = record_statements();

    db::transaction(async |_| ensure_may_grant(&ada, std::slice::from_ref(&sales), &[]).await).await?;

    let statements = taken(&statements);
    let position = |found: &dyn Fn(&str) -> bool| statements.iter().position(|statement| found(statement));
    let begin = position(&|statement| statement == "begin");
    let lock = position(&|statement| {
        statement.starts_with(r#"select "is_system" from "roles" where "id" in ("#) && statement.ends_with(" for share")
    });
    let read = position(&|statement| statement.contains(r#"from "role_permissions""#));
    let commit = position(&|statement| statement == "commit");
    match (begin, lock, read, commit) {
        (Some(begin), Some(lock), Some(read), Some(commit)) => {
            assert!(begin < lock && lock < read && read < commit, "{statements:#?}");
        }
        _ => panic!("what the roles grant read without holding them: {statements:#?}"),
    }

    Ok(())
}

/// Another administrator deletes "Support" and commits while the password is checked, before the change locks the
/// role's row: what a change finds once it got the lock after waiting for that deletion.
struct DeletedMeanwhile;

impl PasswordConfirmation for DeletedMeanwhile {
    async fn confirm(&self, _request: &Request, _password: &Password) -> laravel::Result<()> {
        db::table("roles").filter(col("name").eq("Support")).delete().await?;

        Ok(())
    }
}

fn deleting_while_the_password_is_checked() -> Application {
    common::configure_with(
        PermissionsServiceProvider::new::<User>(catalog())
            .keep_for_self([MANAGE_ROLES])
            .confirm_passwords_with(DeletedMeanwhile)
            .other_holders([ROBOT_TABLES]),
    )
    .create()
}

/// Another administrator renames "Support" and takes viewing contacts from it while the password is checked.
struct ChangedMeanwhile;

impl PasswordConfirmation for ChangedMeanwhile {
    async fn confirm(&self, _request: &Request, _password: &Password) -> laravel::Result<()> {
        let mut support = Role::query().filter(Role::name.eq("Support")).first_or_fail().await?;
        support.revoke(&VIEW_CONTACTS).await?;
        update!(support { name: "Help desk" }).await?;

        Ok(())
    }
}

fn changing_while_the_password_is_checked() -> Application {
    common::configure_with(PermissionsServiceProvider::new::<User>(catalog()).confirm_passwords_with(ChangedMeanwhile))
        .create()
}

#[laravel::test(app = changing_while_the_password_is_checked)]
async fn what_the_form_changes_applies_to_the_role_under_the_lock(app: Application) -> laravel::Result<()> {
    let ada = admin().await?;
    ada.give_permission(&DELETE_CONTACTS).await?;
    let support = create!(Role { name: "Support" }).await?;
    support.grant(&VIEW_CONTACTS).await?;

    app.patch(format!("/admin/roles/{}", support.id))
        .acting_as(&ada)
        .json(json!({
            "name": "Support",
            "name_seen": "Support",
            "permissions": ["crm.contacts.view", "crm.contacts.delete"],
            "permissions_seen": ["crm.contacts.view"],
            "current_password": "secret",
        }))
        .await;

    let support = Role::find_or_fail(support.id).await?;
    assert_eq!(support.name, "Help desk");
    assert_eq!(support.permissions().await?, [DELETE_CONTACTS]);

    Ok(())
}

/// Someone else already took away what the sender only left as it was: nobody gains or loses anything, so no password.
#[laravel::test(app = common::create)]
async fn a_form_that_changes_nothing_by_now_needs_no_password(app: Application) -> laravel::Result<()> {
    let ada = admin().await?;
    let support = create!(Role { name: "Support" }).await?;
    ada.assign_role(&support).await?;
    let save = async |seen| {
        app.patch(format!("/admin/roles/{}", support.id))
            .acting_as(&ada)
            .json(json!({
                "name": "Support",
                "permissions": ["crm.contacts.view"],
                "permissions_seen": seen,
            }))
            .await
    };

    save(json!([])).await.assert_invalid(&["current_password"]);
    save(json!(["crm.contacts.view"])).await.assert_ok();
    assert_eq!(support.permissions().await?, []);

    Ok(())
}

#[laravel::test(app = deleting_while_the_password_is_checked)]
async fn a_role_deleted_before_the_lock_is_not_found(app: Application) -> laravel::Result<()> {
    let ada = admin().await?;

    let support = create!(Role { name: "Support" }).await?;
    app.put(format!("/admin/roles/{}", support.id))
        .acting_as(&ada)
        .json(json!({ "name": "Support", "permissions": ["crm.contacts.view"], "current_password": "secret" }))
        .await
        .assert_not_found();
    app.assert_model_missing(&support).await;
    assert_eq!(Vec::from_iter(support.permissions().await?), Vec::<Permission>::new());

    let support = create!(Role { name: "Support" }).await?;
    app.delete(format!("/admin/roles/{}", support.id))
        .acting_as(&ada)
        .json(json!({ "current_password": "secret" }))
        .await
        .assert_not_found();
    app.assert_model_missing(&support).await;

    Ok(())
}

#[laravel::test(app = common::create)]
async fn creating_or_renaming_a_role_reads_the_names_under_a_lock(app: Application) -> laravel::Result<()> {
    let ada = admin().await?;
    let statements = record_statements();

    app.post("/admin/roles")
        .acting_as(&ada)
        .json(json!({ "name": "Support", "permissions": [] }))
        .await
        .assert_created();
    assert_names_read_under_lock(&taken(&statements), r#"insert into "roles""#, driver()?);

    let support = Role::query().first_or_fail().await?;
    app.put(format!("/admin/roles/{}", support.id))
        .acting_as(&ada)
        .json(json!({ "name": "Helpdesk", "permissions": [] }))
        .await
        .assert_ok();
    assert_names_read_under_lock(&taken(&statements), r#"update "roles""#, driver()?);

    Ok(())
}

/// Whether the statements hold roles for share, inside a transaction that hasn't committed yet.
fn roles_held_in_the_transaction(statements: &[String]) -> bool {
    let begin = statements.iter().position(|statement| statement == "begin");
    let lock = statements.iter().position(|statement| {
        statement.starts_with(r#"select "is_system" from "roles" where "id" in ("#) && statement.ends_with(" for share")
    });
    let commit = statements.iter().position(|statement| statement == "commit");

    matches!((begin, lock, commit), (Some(begin), Some(lock), Some(commit)) if begin < lock && lock < commit)
}

#[laravel::test(app = common::create)]
async fn the_roles_to_give_are_held_whoever_gives_them(_app: Application) -> laravel::Result<()> {
    if !runs_on(driver()? != Driver::Sqlite, "databases with row locks")? {
        return Ok(());
    }
    let root = root().await?;
    let ada = admin().await?;
    let sales = create!(Role { name: "Sales" }).await?;
    let bob = User::named("Bob").await?;
    bob.assign_role(&sales).await?;
    let statements = record_statements();

    db::transaction(async |_| ensure_may_grant(&root, std::slice::from_ref(&sales), &[]).await).await?;
    let by_a_super_admin = taken(&statements);
    assert!(
        roles_held_in_the_transaction(&by_a_super_admin),
        "{by_a_super_admin:#?}"
    );

    db::transaction(async |_| ensure_may_grant_to(&ada, &bob, std::slice::from_ref(&sales), &[]).await).await?;
    let kept = taken(&statements);
    assert!(roles_held_in_the_transaction(&kept), "{kept:#?}");

    Ok(())
}

// Even with nothing to give, the holder is held, and only that: a change that takes everything away holds the holder
// before its own row, as every other change does. One lock, on PostgreSQL by key, on MySQL and MariaDB the user's row;
// SQLite writes one transaction at a time and holds nothing.
#[laravel::test(app = common::create)]
async fn nothing_to_give_still_holds_the_holder_once(_app: Application) -> laravel::Result<()> {
    let ada = admin().await?;
    let bob = User::named("Bob").await?;
    let statements = record_statements();

    db::transaction(async |_| ensure_may_grant_to(&ada, &bob, &[], &[]).await).await?;

    let statements = taken(&statements);
    let in_transaction: Vec<&str> = statements
        .iter()
        .map(String::as_str)
        .filter(|statement| !matches!(*statement, "begin" | "commit"))
        .collect();
    let holds_bob = |statement: &str| {
        statement.contains("pg_advisory_xact_lock(")
            || statement.starts_with(r#"select "id" from "users" where "id" = "#) && statement.ends_with(" for update")
    };
    let expected = usize::from(driver()? != Driver::Sqlite);
    assert_eq!(
        in_transaction.iter().filter(|statement| holds_bob(statement)).count(),
        expected,
        "{statements:#?}"
    );
    assert_eq!(in_transaction.len(), expected, "nothing besides: {statements:#?}");

    Ok(())
}

fn refusal(result: laravel::Result<()>) -> Vec<(String, String)> {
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

/// Another administrator deletes "Sales" and commits after the page loaded it, before it is given: the giving says
/// the role is gone, instead of failing on the holder table's foreign key.
#[laravel::test(app = common::create)]
async fn a_role_deleted_after_it_was_loaded_is_unknown(_app: Application) -> laravel::Result<()> {
    let root = root().await?;
    let ada = admin().await?;
    let support = create!(Role { name: "Support" }).await?;
    let sales = create!(Role { name: "Sales" }).await?;
    let bob = User::named("Bob").await?;
    bob.assign_role(&support).await?;
    let chosen = [support.clone(), sales.clone()];

    db::table("roles").filter(col("id").eq(sales.id)).delete().await?;

    let giving = async |by: &User| {
        Box::pin(db::transaction(async |_| {
            ensure_may_grant_to(by, &bob, &chosen, &[]).await?;
            bob.sync_roles(&chosen).await
        }))
        .await
    };
    let unknown = [("roles".to_owned(), UNKNOWN_ROLE.to_owned())];
    assert_eq!(refusal(giving(&root).await), unknown);
    assert_eq!(refusal(giving(&ada).await), unknown);
    assert_eq!(refusal(bob.sync_roles(&chosen).await), unknown);
    assert_eq!(refusal(bob.sync_access(&chosen, &[VIEW_CONTACTS]).await), unknown);

    let held: Vec<i64> = bob.roles().await?.iter().map(|role| role.id).collect();
    assert_eq!(held, [support.id]);
    assert!(
        bob.direct_permissions().await?.is_empty(),
        "nothing of a refused change stays"
    );

    Ok(())
}
