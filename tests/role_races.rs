//! Two changes of one role, or of one holder's roles or permissions, at the same time, each in a transaction on a
//! connection of its own, as two requests make them. A test's queries all run over one connection, in a transaction
//! that never commits, so these run in a second application on the test's database, whose transactions commit; the
//! test removes what they wrote. SQLite writes one transaction at a time: nothing races there.

mod common;

use std::collections::BTreeSet;
use std::io::Write;
use std::time::{Duration, Instant};

use common::{DELETE_CONTACTS, MANAGE_ROLES, User, VIEW_CONTACTS};
use laravel::db::{self, Driver};
use laravel::event;
use laravel::model::create;
use laravel::prelude::*;
use laravel::task;
use laravel_rust_permissions::events::{RoleUpdated, RolesChanged};
use laravel_rust_permissions::{
    HasPermissions, Permission, PermissionsServiceProvider, Role, ensure_may_grant, ensure_may_grant_to,
};
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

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

/// The application on the test's own database, whose transactions commit; none on SQLite, where the test says on
/// stderr, past the test harness's capture, that it was skipped.
async fn committing() -> laravel::Result<Option<Application>> {
    let database = match db::default_connection()?.driver() {
        Driver::Sqlite => {
            let test = std::thread::current().name().unwrap_or("a test").to_owned();
            writeln!(
                std::io::stderr(),
                "skipped {test}: SQLite writes one transaction at a time"
            )?;
            return Ok(None);
        }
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

/// Says through `held` that the caller's transaction holds what it took, then keeps it open until another connection
/// to this database waits for a lock, and says whether one came within [`PATIENCE`]: a change that came only once the
/// first was done would meet nothing and prove nothing. The second change starts at `held`, or once the first has
/// failed and dropped it.
async fn until_someone_waits(held: &UnboundedSender<()>) -> laravel::Result<bool> {
    held.send(())?;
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
    let (held, mut holding) = unbounded_channel();
    let open = task::spawn({
        let role = role.clone();
        async move {
            Box::pin(db::transaction(async |_| {
                first.make(&role).await?;
                until_someone_waits(&held).await
            }))
            .await
        }
    });
    holding.recv().await;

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

/// A change of a holder's roles or direct permissions, of the roles named [`HOLDING`] or of permissions.
#[derive(Clone, Copy)]
enum HolderChange {
    SyncRoles(&'static [&'static str]),
    AssignRole(&'static str),
    SyncPermissions(&'static [Permission]),
    GivePermission(Permission),
    SyncAccess(&'static [&'static str], &'static [Permission]),
}

impl HolderChange {
    async fn make(self, holder: &User) -> laravel::Result<()> {
        match self {
            Self::SyncRoles(names) => holder.sync_roles(&holding(names).await?).await,
            Self::AssignRole(name) => holder.assign_role(&holding(&[name]).await?[0]).await,
            Self::SyncPermissions(permissions) => holder.sync_permissions(permissions).await,
            Self::GivePermission(permission) => holder.give_permission(&permission).await,
            Self::SyncAccess(names, permissions) => holder.sync_access(&holding(names).await?, permissions).await,
        }
    }
}

/// The roles a holder's changes race with, their own names so that a run killed before it deleted them leaves nothing
/// the next run doesn't clear.
const HOLDING: [&str; 3] = ["Holding A", "Holding B", "Holding C"];

async fn holding(names: &[&str]) -> laravel::Result<Vec<Role>> {
    Role::query().filter(Role::name.is_in(names.to_vec())).get().await
}

/// What came of two changes of one holder at the same time.
struct HolderRaced {
    /// What the second change answered.
    answer: laravel::Result<()>,
    /// The names of the holder's roles once both are done.
    roles: Vec<String>,
    /// The holder's direct permissions once both are done.
    permissions: Vec<Permission>,
    /// Whether the second change came while the first held what it took, and waited for it.
    met: bool,
}

/// Makes `first` in a transaction that stays open until `second`, made meanwhile, waits for it, then deletes the
/// holder and the roles, whatever either of them answered.
async fn race_for_holder(first: HolderChange, second: HolderChange) -> laravel::Result<HolderRaced> {
    User::query().filter(User::name.eq(RACING)).delete().await?;
    Role::query()
        .filter(Role::name.is_in(HOLDING.to_vec()))
        .delete()
        .await?;
    for name in HOLDING {
        create!(Role { name }).await?;
    }
    let holder = User::named(RACING).await?;
    let (held, mut holding) = unbounded_channel();
    let open = task::spawn({
        let holder = holder.clone();
        async move {
            Box::pin(db::transaction(async |_| {
                first.make(&holder).await?;
                until_someone_waits(&held).await
            }))
            .await
        }
    });
    holding.recv().await;

    let answer = task::spawn({
        let holder = holder.clone();
        async move { second.make(&holder).await }
    })
    .await;
    let committed = open.await;
    let roles = holder.roles().await?.into_iter().map(|role| role.name).collect();
    let permissions = holder.direct_permissions().await?.into_iter().collect();
    holder.delete().await?;
    Role::query()
        .filter(Role::name.is_in(HOLDING.to_vec()))
        .delete()
        .await?;

    Ok(HolderRaced {
        answer: answer?,
        roles,
        permissions,
        met: committed??,
    })
}

#[laravel::test(app = common::create)]
async fn syncing_a_holders_roles_twice_at_once_gives_the_second_set(_app: Application) -> laravel::Result<()> {
    let Some(racing) = committing().await? else {
        return Ok(());
    };

    let raced = racing
        .scope(async || {
            race_for_holder(
                HolderChange::SyncRoles(&["Holding A", "Holding B"]),
                HolderChange::SyncRoles(&["Holding B", "Holding C"]),
            )
            .await
        })
        .await?;

    assert!(raced.met, "the second change never waited for the first");
    raced.answer?;
    assert_eq!(raced.roles, ["Holding B", "Holding C"]);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn setting_a_holders_access_while_its_roles_are_synced_waits_and_keeps_both(
    _app: Application,
) -> laravel::Result<()> {
    let Some(racing) = committing().await? else {
        return Ok(());
    };

    let raced = racing
        .scope(async || {
            race_for_holder(
                HolderChange::SyncRoles(&["Holding A"]),
                HolderChange::SyncAccess(&["Holding B", "Holding C"], &[VIEW_CONTACTS]),
            )
            .await
        })
        .await?;
    let reversed = racing
        .scope(async || {
            race_for_holder(
                HolderChange::SyncAccess(&["Holding A", "Holding B"], &[VIEW_CONTACTS]),
                HolderChange::SyncPermissions(&[MANAGE_ROLES]),
            )
            .await
        })
        .await?;

    assert!(raced.met, "setting the access never waited for the sync");
    raced.answer?;
    assert_eq!(
        (raced.roles, raced.permissions),
        (
            vec!["Holding B".to_owned(), "Holding C".to_owned()],
            vec![VIEW_CONTACTS]
        )
    );
    assert!(reversed.met, "the sync never waited for setting the access");
    reversed.answer?;
    assert_eq!(
        (reversed.roles, reversed.permissions),
        (vec!["Holding A".to_owned(), "Holding B".to_owned()], vec![MANAGE_ROLES])
    );

    Ok(())
}

#[laravel::test(app = common::create)]
async fn syncing_a_holders_roles_while_one_is_assigned_keeps_it_once(_app: Application) -> laravel::Result<()> {
    let Some(racing) = committing().await? else {
        return Ok(());
    };

    let raced = racing
        .scope(async || {
            race_for_holder(
                HolderChange::AssignRole("Holding A"),
                HolderChange::SyncRoles(&["Holding A", "Holding B"]),
            )
            .await
        })
        .await?;

    assert!(raced.met, "the second change never waited for the first");
    raced.answer?;
    assert_eq!(raced.roles, ["Holding A", "Holding B"]);

    Ok(())
}

#[laravel::test(app = common::create)]
async fn syncing_a_holders_permissions_twice_at_once_gives_the_second_set(_app: Application) -> laravel::Result<()> {
    let Some(racing) = committing().await? else {
        return Ok(());
    };

    let raced = racing
        .scope(async || {
            race_for_holder(
                HolderChange::SyncPermissions(&[VIEW_CONTACTS, DELETE_CONTACTS]),
                HolderChange::SyncPermissions(&[DELETE_CONTACTS, MANAGE_ROLES]),
            )
            .await
        })
        .await?;

    assert!(raced.met, "the second change never waited for the first");
    raced.answer?;
    let mut expected = vec![DELETE_CONTACTS, MANAGE_ROLES];
    expected.sort();
    assert_eq!(raced.permissions, expected);

    Ok(())
}

/// How many times new holders change their entries at once: a deadlock needs the changes to interleave, so one round
/// could miss it.
const ROUNDS: usize = 10;

/// What each holder's transaction waits between its two changes, so that the others' come in between.
const BETWEEN_CHANGES: Duration = Duration::from_millis(50);

/// New holders without any entry yet, each giving itself a role and a permission in one transaction while the others
/// give theirs: changes of different holders never wait for each other in a circle.
#[laravel::test(app = common::create)]
async fn new_holders_given_roles_and_permissions_at_once_dont_deadlock(_app: Application) -> laravel::Result<()> {
    let Some(racing) = committing().await? else {
        return Ok(());
    };

    racing
        .scope(async || {
            let names = ["Racing Ada", "Racing Bob", "Racing Cyd", "Racing Dee"];
            User::query().filter(User::name.is_in(names.to_vec())).delete().await?;
            Role::query()
                .filter(Role::name.is_in(HOLDING.to_vec()))
                .delete()
                .await?;
            for name in HOLDING {
                create!(Role { name }).await?;
            }

            let mut failed = Vec::new();
            for _ in 0..ROUNDS {
                let mut holders = Vec::new();
                let mut running = Vec::new();
                for (turn, name) in names.into_iter().enumerate() {
                    let role = HolderChange::AssignRole(HOLDING[turn % HOLDING.len()]);
                    let permission = HolderChange::GivePermission(VIEW_CONTACTS);
                    let (first, second) = if turn % 2 == 0 {
                        (role, permission)
                    } else {
                        (permission, role)
                    };
                    let holder = User::named(name).await?;
                    holders.push(holder.clone());
                    running.push(task::spawn(async move {
                        Box::pin(db::transaction(async |_| {
                            first.make(&holder).await?;
                            task::sleep(BETWEEN_CHANGES).await;
                            second.make(&holder).await
                        }))
                        .await
                    }));
                }
                for change in running {
                    if let Err(error) = change.await? {
                        failed.push(error.to_string());
                    }
                }
                for holder in holders {
                    holder.delete().await?;
                }
            }
            Role::query()
                .filter(Role::name.is_in(HOLDING.to_vec()))
                .delete()
                .await?;

            assert!(
                failed.is_empty(),
                "{} of {} holders failed: {failed:?}",
                failed.len(),
                ROUNDS * names.len()
            );

            Ok(())
        })
        .await
}

/// What the holder holds once a sync that read them before is done.
struct SyncedAfterReading {
    answer: laravel::Result<()>,
    roles: Vec<String>,
    permissions: BTreeSet<Permission>,
    /// Whether the change meanwhile came between the check and the sync, and waited for them.
    met: bool,
}

/// Checks in a transaction that an admin may give a holder holding "Holding A" the role "Holding B" and the permission
/// to view contacts, as `ensure_may_grant_to` asks, then syncs these. Between the check and the sync another
/// connection commits `meanwhile` for the same holder.
async fn sync_after_reading(meanwhile: [HolderChange; 2]) -> laravel::Result<SyncedAfterReading> {
    User::query()
        .filter(User::name.is_in(vec![RACING, "Racing admin"]))
        .delete()
        .await?;
    Role::query()
        .filter(Role::name.is_in(HOLDING.to_vec()))
        .delete()
        .await?;
    for name in HOLDING {
        create!(Role { name }).await?;
    }
    let holder = User::named(RACING).await?;
    holder.sync_roles(&holding(&[HOLDING[0]]).await?).await?;
    let admin = User {
        is_super_admin: true,
        ..create!(User {
            name: "Racing admin",
            password: "secret"
        })
        .await?
    };
    let given = holding(&[HOLDING[1]]).await?;

    let (held, mut holding) = unbounded_channel();
    let syncing = task::spawn({
        let holder = holder.clone();
        async move {
            Box::pin(db::transaction(async |_| {
                ensure_may_grant_to(&admin, &holder, &given, &[VIEW_CONTACTS]).await?;
                let met = until_someone_waits(&held).await?;
                holder.sync_roles(&given).await?;
                holder.sync_permissions(&[VIEW_CONTACTS]).await?;
                Ok(met)
            }))
            .await
        }
    });
    holding.recv().await;
    for change in meanwhile {
        change.make(&holder).await?;
    }
    let (answer, met) = match syncing.await? {
        Ok(met) => (Ok(()), met),
        Err(error) => (Err(error), false),
    };

    let synced = SyncedAfterReading {
        answer,
        met,
        roles: holder.roles().await?.into_iter().map(|role| role.name).collect(),
        permissions: holder.direct_permissions().await?,
    };
    holder.delete().await?;
    User::query().filter(User::name.eq("Racing admin")).delete().await?;
    Role::query()
        .filter(Role::name.is_in(HOLDING.to_vec()))
        .delete()
        .await?;

    Ok(synced)
}

/// A change of the holder that comes while an admin checks what they may give it and then gives it waits for both,
/// and comes after: what the check read is still what the holder holds when the sync replaces it. The sync stands as
/// given, and the change after it adds to it. Before, the check read the holder without holding it, the change slipped
/// in between, and on MariaDB the sync could fail as the rows changed since it read them.
#[laravel::test(app = common::create)]
async fn a_change_of_the_holder_waits_for_a_check_and_the_sync_after_it(_app: Application) -> laravel::Result<()> {
    let Some(racing) = committing().await? else {
        return Ok(());
    };

    racing
        .scope(async || {
            for (meanwhile, roles, permissions) in [
                (
                    [
                        HolderChange::AssignRole(HOLDING[2]),
                        HolderChange::GivePermission(DELETE_CONTACTS),
                    ],
                    vec![HOLDING[1], HOLDING[2]],
                    BTreeSet::from([DELETE_CONTACTS, VIEW_CONTACTS]),
                ),
                (
                    [
                        HolderChange::AssignRole(HOLDING[1]),
                        HolderChange::GivePermission(VIEW_CONTACTS),
                    ],
                    vec![HOLDING[1]],
                    BTreeSet::from([VIEW_CONTACTS]),
                ),
            ] {
                let synced = sync_after_reading(meanwhile).await?;
                synced.answer?;
                assert!(synced.met, "the change meanwhile never waited for the check");
                assert_eq!(synced.roles, roles);
                assert_eq!(synced.permissions, permissions);
            }

            Ok(())
        })
        .await
}

/// What came of keeping a role that another admin took away meanwhile.
struct KeptMeanwhile {
    /// What the check and the sync answered.
    answer: laravel::Result<()>,
    /// The names of the holder's roles once both are done.
    roles: Vec<String>,
    /// How many `RolesChanged` told that the role came back.
    given_back: usize,
    /// Whether the check came while the role was being taken away, and waited for it.
    met: bool,
}

/// The holder holds "Holding A", which grants viewing contacts, and "Holding B", which grants deleting them. Another
/// admin takes "Holding B" away in a transaction that stays open until someone waits for it; meanwhile the racing
/// admin, who holds "Holding A" or is a super admin, checks and syncs the holder to both roles, keeping "Holding B".
async fn keep_a_role_taken_away_meanwhile(super_admin: bool) -> laravel::Result<KeptMeanwhile> {
    User::query()
        .filter(User::name.is_in(vec![RACING, "Racing admin"]))
        .delete()
        .await?;
    Role::query()
        .filter(Role::name.is_in(HOLDING.to_vec()))
        .delete()
        .await?;
    let viewing = create!(Role { name: HOLDING[0] }).await?;
    viewing.grant(&VIEW_CONTACTS).await?;
    let deleting = create!(Role { name: HOLDING[1] }).await?;
    deleting.grant(&DELETE_CONTACTS).await?;
    let both = [viewing.clone(), deleting.clone()];
    let holder = User::named(RACING).await?;
    holder.sync_roles(&both).await?;
    let admin = User {
        is_super_admin: super_admin,
        ..create!(User {
            name: "Racing admin",
            password: "secret"
        })
        .await?
    };
    admin.sync_roles(std::slice::from_ref(&viewing)).await?;
    let events = event::fake();

    let (held, mut holding) = unbounded_channel();
    let taking = task::spawn({
        let (holder, deleting) = (holder.clone(), deleting.clone());
        async move {
            Box::pin(db::transaction(async |_| {
                holder.remove_role(&deleting).await?;
                until_someone_waits(&held).await
            }))
            .await
        }
    });
    holding.recv().await;
    let answer = Box::pin(db::transaction(async |_| {
        ensure_may_grant_to(&admin, &holder, &both, &[]).await?;
        holder.sync_roles(&both).await
    }))
    .await;
    let met = taking.await??;

    let kept = KeptMeanwhile {
        answer,
        roles: holder.roles().await?.into_iter().map(|role| role.name).collect(),
        given_back: events
            .dispatched::<RolesChanged>()
            .iter()
            .filter(|changed| {
                !changed.before.iter().any(|name| name == HOLDING[1])
                    && changed.after.iter().any(|name| name == HOLDING[1])
            })
            .count(),
        met,
    };
    holder.delete().await?;
    admin.delete().await?;
    Role::query()
        .filter(Role::name.is_in(HOLDING.to_vec()))
        .delete()
        .await?;

    Ok(kept)
}

/// An admin who isn't a super admin keeps a role of a holder that another admin is taking away. The check waits for
/// that, reads the holder without the role, and counts keeping it as giving it: the admin doesn't hold what it grants,
/// so it is refused. Before, the check read the holder before the role was gone, kept it unchecked, and the sync gave
/// it back.
#[laravel::test(app = common::create)]
async fn a_role_taken_away_meanwhile_is_checked_when_it_is_kept(_app: Application) -> laravel::Result<()> {
    let Some(racing) = committing().await? else {
        return Ok(());
    };

    let kept = racing
        .scope(async || keep_a_role_taken_away_meanwhile(false).await)
        .await?;

    assert!(kept.met, "the check came while the role was being taken away");
    let refused = kept.answer.expect_err("giving the role back is refused");
    assert!(refused.to_string().contains("only grant what you hold"), "{refused}");
    assert_eq!(kept.roles, [HOLDING[0]]);
    assert_eq!(kept.given_back, 0);

    Ok(())
}

/// A super admin keeps a role of a holder that another admin is taking away: the role comes back, and `RolesChanged`
/// says so, with the role missing before. Before, on MySQL the sync read the roles as its transaction first saw them,
/// found them unchanged and told nobody, and on MariaDB it failed.
#[laravel::test(app = common::create)]
async fn a_role_given_back_after_it_was_taken_away_is_told(_app: Application) -> laravel::Result<()> {
    let Some(racing) = committing().await? else {
        return Ok(());
    };

    let kept = racing
        .scope(async || keep_a_role_taken_away_meanwhile(true).await)
        .await?;

    assert!(kept.met, "the check came while the role was being taken away");
    kept.answer?;
    assert_eq!(kept.roles, [HOLDING[0], HOLDING[1]]);
    assert_eq!(kept.given_back, 1);

    Ok(())
}

/// Checks in a transaction that an admin may give two roles, as `ensure_may_grant` asks, then holds the transaction
/// until a grant to one of them waits for it. With only two roles and fresh statistics, MySQL reads them through the
/// index on their names, which locks the index but not the rows, unless a column outside it is read.
#[laravel::test(app = common::create)]
async fn a_role_checked_for_giving_gains_no_permission_before_it_is_given(_app: Application) -> laravel::Result<()> {
    let Some(racing) = committing().await? else {
        return Ok(());
    };

    racing
        .scope(async || {
            User::query().filter(User::name.eq("Racing admin")).delete().await?;
            Role::query()
                .filter(Role::name.is_in(HOLDING.to_vec()))
                .delete()
                .await?;
            let mut roles = Vec::new();
            for name in &HOLDING[..2] {
                roles.push(create!(Role { name: *name }).await?);
            }
            if db::default_connection()?.driver() != Driver::Postgres {
                db::query!("ANALYZE TABLE roles").statement().await?;
            }
            let admin = User {
                is_super_admin: true,
                ..User::named("Racing admin").await?
            };

            let (held, mut holding) = unbounded_channel();
            let checking = task::spawn({
                let roles = roles.clone();
                async move {
                    Box::pin(db::transaction(async |_| {
                        ensure_may_grant(&admin, &roles, &[]).await?;
                        until_someone_waits(&held).await
                    }))
                    .await
                }
            });
            holding.recv().await;
            let granted = roles[1].grant(&DELETE_CONTACTS).await;
            let met = checking.await??;

            User::query().filter(User::name.eq("Racing admin")).delete().await?;
            Role::query()
                .filter(Role::name.is_in(HOLDING.to_vec()))
                .delete()
                .await?;

            granted?;
            assert!(met, "the role was changed while it was held for giving");

            Ok(())
        })
        .await
}

/// A user deleted while a role is given to them, in a transaction that stays open until the giving waits for it: on
/// MySQL and MariaDB, where the giving holds the user's row, it finds the row gone and answers `404`, writing nothing.
/// Before, it took the empty lock for held and wrote an entry for a user that was gone, or failed with `500` where the
/// holder table has a foreign key.
#[laravel::test(app = common::create)]
async fn giving_a_role_to_a_user_deleted_meanwhile_answers_not_found(_app: Application) -> laravel::Result<()> {
    let Some(racing) = committing().await? else {
        return Ok(());
    };
    if db::default_connection()?.driver() == Driver::Postgres {
        writeln!(
            std::io::stderr(),
            "skipped giving_a_role_to_a_user_deleted_meanwhile_answers_not_found: Postgres holds no user's row"
        )?;
        return Ok(());
    }

    racing
        .scope(async || {
            User::query().filter(User::name.eq(RACING)).delete().await?;
            Role::query().filter(Role::name.eq(HOLDING[0])).delete().await?;
            let role = create!(Role { name: HOLDING[0] }).await?;
            let holder = User::named(RACING).await?;

            let (held, mut holding) = unbounded_channel();
            let deleting = task::spawn({
                let holder = holder.clone();
                async move {
                    Box::pin(db::transaction(async |_| {
                        User::query().filter(User::id.eq(holder.id)).delete().await?;
                        until_someone_waits(&held).await
                    }))
                    .await
                }
            });
            holding.recv().await;
            let given = holder.assign_role(&role).await;
            let met = deleting.await??;

            let entries = db::table("user_roles")
                .filter(db::col("user_id").eq(holder.id))
                .count()
                .await?;
            role.delete().await?;
            assert!(met, "the giving came while the user was being deleted");
            assert_eq!(given.map_err(|error| error.status().as_u16()), Err(404));
            assert_eq!(entries, 0);

            Ok(())
        })
        .await
}
