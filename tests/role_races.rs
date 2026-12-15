//! Two changes of one role at the same time, each in a transaction on a connection of its own, as two requests make
//! them. A test's queries all run over one connection, in a transaction that never commits, so these run in a second
//! application on the test's database, whose transactions commit; the test removes what they wrote. SQLite writes one
//! transaction at a time: nothing races there.

mod common;

use std::time::{Duration, Instant};

use common::{User, VIEW_CONTACTS};
use laravel::db::{self, Driver};
use laravel::event;
use laravel::model::create;
use laravel::prelude::*;
use laravel::task;
use laravel_rust_permissions::events::RoleUpdated;
use laravel_rust_permissions::{Permission, PermissionsServiceProvider, Role};

#[derive(Clone, Copy)]
enum Change {
    Grant,
    Revoke,
    Sync,
}

impl Change {
    async fn make(self, role: &Role) -> laravel::Result<()> {
        match self {
            Self::Grant => role.grant(&VIEW_CONTACTS).await,
            Self::Revoke => role.revoke(&VIEW_CONTACTS).await,
            Self::Sync => role.sync_permissions(&[VIEW_CONTACTS]).await,
        }
    }
}

/// The application on the test's own database, whose transactions commit; none on SQLite.
async fn committing() -> laravel::Result<Option<Application>> {
    let database = match db::default_connection()?.driver() {
        Driver::Sqlite => return Ok(None),
        Driver::Postgres => db::query!("SELECT current_database()").scalar::<String>().await?,
        _ => db::query!("SELECT database()").scalar::<String>().await?,
    }
    .or_abort(500)?;
    let url = std::env::var("DATABASE_URL")?;
    let (server, _) = url.rsplit_once('/').or_abort(500)?;

    Ok(Some(
        common::configure_without_refresh(PermissionsServiceProvider::new::<User>(common::catalog()))
            .with_env("DATABASE_URL", format!("{server}/{database}"))
            .create(),
    ))
}

/// How long the first change holds its transaction at most, waiting for the second to queue up behind it.
const PATIENCE: Duration = Duration::from_secs(5);

/// How long the second change waits before it starts, so that it comes while the first holds.
const UNTIL_HELD: Duration = Duration::from_millis(150);

/// Holds the caller's transaction until another connection to this database waits for a lock, and says whether one
/// came within [`PATIENCE`]: a change that came only once the first was done would meet nothing and prove nothing.
async fn until_someone_waits() -> laravel::Result<bool> {
    let holding = Instant::now();
    while holding.elapsed() < PATIENCE {
        if waiting_for_a_lock().await? > 0 {
            return Ok(true);
        }
        task::sleep(Duration::from_millis(10)).await;
    }

    Ok(false)
}

/// How many other connections to this database wait for a lock.
async fn waiting_for_a_lock() -> laravel::Result<i64> {
    let waiting = if db::default_connection()?.driver() == Driver::Postgres {
        // A transaction reads the activity of the others as it was at its first look, until it lets that go.
        db::query!("SELECT pg_stat_clear_snapshot()").statement().await?;
        db::query!(
            "SELECT count(*) FROM pg_stat_activity WHERE datname = current_database() AND wait_event_type = 'Lock'"
        )
        .scalar::<i64>()
        .await?
    } else {
        // A prepared statement that waits for a row lock shows in none of MariaDB's lock tables, only as a statement
        // that doesn't end: one running a second, while this transaction holds, waits for it.
        db::query!(
            "SELECT count(*) FROM information_schema.processlist \
             WHERE db = database() AND id <> connection_id() AND command IN ('Query', 'Execute') AND time >= 1"
        )
        .scalar::<i64>()
        .await?
    };

    Ok(waiting.unwrap_or_default())
}

/// What came of two changes at the same time.
struct Raced {
    /// What the second change answered.
    answer: laravel::Result<()>,
    /// What the role grants once both are done.
    granted: Vec<Permission>,
    /// How many changes the role told of.
    updates: usize,
    /// Whether the second change came while the first held what it took, and waited for it.
    met: bool,
}

/// The name of the role two changes race for, its own so that a run killed before it deleted the role leaves nothing
/// the next run doesn't clear.
const RACING: &str = "Racing";

/// Makes `first` in a transaction that stays open until `second`, made meanwhile, waits for it, then deletes the role,
/// whatever either of them answered: what this writes commits, and no test's rollback takes it away.
async fn race(first: Change, second: Change) -> laravel::Result<Raced> {
    let events = event::fake();
    Role::query().filter(Role::name.eq(RACING)).delete().await?;
    let role = create!(Role { name: RACING }).await?;
    let open = task::spawn({
        let role = role.clone();
        async move {
            Box::pin(db::transaction(async |_| {
                first.make(&role).await?;
                until_someone_waits().await
            }))
            .await
        }
    });
    task::sleep(UNTIL_HELD).await;

    let answer = task::spawn({
        let role = role.clone();
        async move { second.make(&role).await }
    })
    .await;
    let committed = open.await;
    let granted = role.permissions().await;
    role.delete().await?;

    Ok(Raced {
        answer: answer?,
        granted: granted?,
        updates: events.dispatched::<RoleUpdated>().len(),
        met: committed??,
    })
}

#[laravel::test(app = common::create)]
async fn syncing_while_the_same_permission_is_granted_waits_for_it(_app: Application) -> laravel::Result<()> {
    let Some(racing) = committing().await? else {
        return Ok(());
    };

    let raced = racing.scope(async || race(Change::Grant, Change::Sync).await).await?;

    assert!(raced.met, "the second change never waited for the first");
    raced.answer?;
    assert_eq!(raced.granted, [VIEW_CONTACTS]);
    assert_eq!(raced.updates, 1, "syncing what the role grants by then changes nothing");

    Ok(())
}

#[laravel::test(app = common::create)]
async fn granting_while_the_same_permission_is_synced_waits_for_it(_app: Application) -> laravel::Result<()> {
    let Some(racing) = committing().await? else {
        return Ok(());
    };

    let raced = racing.scope(async || race(Change::Sync, Change::Grant).await).await?;

    assert!(raced.met, "the second change never waited for the first");
    raced.answer?;
    assert_eq!(raced.granted, [VIEW_CONTACTS]);
    assert_eq!(
        raced.updates, 1,
        "granting what the role grants by then changes nothing"
    );

    Ok(())
}

#[laravel::test(app = common::create)]
async fn revoking_while_the_permission_is_synced_waits_for_it(_app: Application) -> laravel::Result<()> {
    let Some(racing) = committing().await? else {
        return Ok(());
    };

    let raced = racing.scope(async || race(Change::Sync, Change::Revoke).await).await?;

    assert!(raced.met, "the second change never waited for the first");
    raced.answer?;
    assert_eq!(raced.granted, Vec::<Permission>::new());
    assert_eq!(raced.updates, 2, "revoking what the sync gave takes it away again");

    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_role_deleted_meanwhile_is_not_found_by_a_change_from_code(_app: Application) -> laravel::Result<()> {
    let support = create!(Role { name: "Support" }).await?;
    Role::query().filter(Role::id.eq(support.id)).delete().await?;

    for change in [Change::Grant, Change::Revoke, Change::Sync] {
        let refused = change.make(&support).await.err().map(|error| error.status().as_u16());
        assert_eq!(refused, Some(404));
    }
    assert_eq!(Vec::from_iter(support.permissions().await?), Vec::<Permission>::new());

    Ok(())
}
