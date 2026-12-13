//! The permissions each holder holds, remembered for the rest of the current request.

use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex, PoisonError};

use laravel::db::{self, col};

use crate::{Catalog, HasPermissions, HolderTables, Permission};

/// What a holder holds.
#[derive(Debug, Default)]
pub(crate) struct Holding {
    /// What grants now: each permission declared in the [`Catalog`].
    pub(crate) granted: BTreeSet<Permission>,
    /// What grants now or once its switched-off group is on: what giving and taking compare.
    pub(crate) with_switched_off: BTreeSet<Permission>,
}

pub(crate) type Held = Arc<Holding>;

/// A holder among all kinds of holders: user 5 and service account 5 are two.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Key {
    pub(crate) tables: HolderTables,
    pub(crate) id: i64,
}

type Remembered = Arc<Mutex<HashMap<Key, Held>>>;

pub(crate) fn key(holder: &(impl HasPermissions + ?Sized)) -> Key {
    Key {
        tables: holder.holder_tables(),
        id: holder.permission_holder_id(),
    }
}

pub(crate) async fn of(key: Key) -> laravel::Result<Held> {
    remember(key.tables, &[key.id]).await?;
    let remembered = remembered().await;
    let held = lock(&remembered).get(&key).map(Arc::clone);

    Ok(held.unwrap_or_default())
}

/// Reads the permissions of all these holders at once, so that a page asking about each of many costs one query.
// One query for every way a permission arrives: through roles, directly, and the whole catalog through a system
// role, flagged by the last column...
pub(crate) async fn remember(tables: HolderTables, ids: &[i64]) -> laravel::Result<()> {
    let remembered = remembered().await;
    let missing: Vec<i64> = {
        let known = lock(&remembered);
        let mut missing: Vec<i64> = ids
            .iter()
            .copied()
            .filter(|&id| !known.contains_key(&Key { tables, id }))
            .collect();
        missing.sort_unstable();
        missing.dedup();
        missing
    };
    if missing.is_empty() {
        return Ok(());
    }

    let holder = format!("h.{} as holder", tables.key);
    let key = format!("h.{}", tables.key);
    let rows: Vec<(i64, String, bool)> = db::union_all([
        db::table(format!("{} as h", tables.roles))
            .join("role_permissions as p", col("p.role_id").eq(col("h.role_id")))
            .select([holder.as_str(), "p.permission"])
            .add_select([db::raw!("false").alias("everything")])
            .filter(col(key.as_str()).is_in(missing.clone())),
        db::table(format!("{} as h", tables.permissions))
            .select([holder.as_str(), "h.permission"])
            .add_select([db::raw!("false").alias("everything")])
            .filter(col(key.as_str()).is_in(missing.clone())),
        db::table(format!("{} as h", tables.roles))
            .join("roles as r", col("r.id").eq(col("h.role_id")))
            .select([holder.as_str(), "r.name"])
            .add_select([db::raw!("true").alias("everything")])
            .filter(col("r.is_system").eq(true) & col(key.as_str()).is_in(missing.clone())),
    ])
    .get()
    .await?;

    let mut held: HashMap<i64, (Vec<String>, bool)> = missing.iter().map(|&id| (id, Default::default())).collect();
    for (id, permission, through_system_role) in rows {
        let (names, everything) = held.entry(id).or_default();
        if through_system_role {
            *everything = true;
        } else {
            names.push(permission);
        }
    }

    let catalog = laravel::resolve::<Catalog>().await?;
    let mut known = lock(&remembered);
    for (id, (names, everything)) in held {
        let holding = if everything {
            Holding {
                granted: catalog.all().collect(),
                with_switched_off: catalog.all_with_switched_off().collect(),
            }
        } else {
            let names = names.iter().map(String::as_str);
            Holding {
                granted: catalog.declared(names.clone()),
                with_switched_off: catalog.declared_or_switched_off(names),
            }
        };
        known.entry(Key { tables, id }).or_insert_with(|| Arc::new(holding));
    }

    Ok(())
}

pub(crate) async fn forget(key: Key) {
    lock(&remembered().await).remove(&key);
}

/// A role changed, which touches every holder of it...
pub(crate) async fn forget_everyone() {
    lock(&remembered().await).clear();
}

async fn remembered() -> Remembered {
    laravel::once(async || Remembered::default()).await
}

fn lock(remembered: &Remembered) -> std::sync::MutexGuard<'_, HashMap<Key, Held>> {
    remembered.lock().unwrap_or_else(PoisonError::into_inner)
}
