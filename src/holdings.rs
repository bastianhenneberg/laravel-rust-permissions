//! The permissions each user holds, remembered for the rest of the current request.

use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex, PoisonError};

use laravel::db::{self, col};

use crate::Catalog;

pub(crate) type Held = Arc<BTreeSet<String>>;

type Remembered = Arc<Mutex<HashMap<i64, Held>>>;

pub(crate) async fn of(user_id: i64) -> laravel::Result<Held> {
    let remembered = remembered().await;

    if let Some(held) = lock(&remembered).get(&user_id) {
        return Ok(Arc::clone(held));
    }

    let held = Arc::new(load(user_id).await?);
    lock(&remembered).insert(user_id, Arc::clone(&held));

    Ok(held)
}

/// Reads the permissions of all these users at once, so that a page asking about each of many costs one query.
pub(crate) async fn remember(user_ids: &[i64]) -> laravel::Result<()> {
    let remembered = remembered().await;
    let missing: Vec<i64> = {
        let known = lock(&remembered);
        let mut missing: Vec<i64> = user_ids.iter().copied().filter(|id| !known.contains_key(id)).collect();
        missing.sort_unstable();
        missing.dedup();
        missing
    };
    if missing.is_empty() {
        return Ok(());
    }

    let rows: Vec<(i64, String, bool)> = db::query!(
        "SELECT user_roles.user_id, role_permissions.permission, false AS everything
           FROM user_roles JOIN role_permissions ON role_permissions.role_id = user_roles.role_id
          WHERE user_roles.user_id IN ({...missing})
         UNION ALL
         SELECT user_id, permission, false FROM user_permissions WHERE user_id IN ({...missing})
         UNION ALL
         SELECT user_roles.user_id, roles.name, true
           FROM user_roles JOIN roles ON roles.id = user_roles.role_id
          WHERE roles.is_system AND user_roles.user_id IN ({...missing})"
    )
    .select_as()
    .await?;

    let mut held: HashMap<i64, (BTreeSet<String>, bool)> = missing.iter().map(|&id| (id, Default::default())).collect();
    for (user_id, permission, through_system_role) in rows {
        let (permissions, everything) = held.entry(user_id).or_default();
        if through_system_role {
            *everything = true;
        } else {
            permissions.insert(permission);
        }
    }

    let catalog = laravel::resolve::<Catalog>().await?;
    let mut known = lock(&remembered);
    for (user_id, (mut permissions, everything)) in held {
        if everything {
            permissions.extend(catalog.names().map(str::to_owned));
        }
        known.entry(user_id).or_insert_with(|| Arc::new(permissions));
    }

    Ok(())
}

pub(crate) async fn forget(user_id: i64) {
    lock(&remembered().await).remove(&user_id);
}

/// A role changed, which touches every user holding it...
pub(crate) async fn forget_everyone() {
    lock(&remembered().await).clear();
}

async fn remembered() -> Remembered {
    laravel::once(async || Remembered::default()).await
}

fn lock(remembered: &Remembered) -> std::sync::MutexGuard<'_, HashMap<i64, Held>> {
    remembered.lock().unwrap_or_else(PoisonError::into_inner)
}

// One query for every way a permission arrives: through roles, directly, and the whole catalog
// through a system role, flagged by the second column...
async fn load(user_id: i64) -> laravel::Result<BTreeSet<String>> {
    let roles = db::table("user_roles")
        .select(["role_id"])
        .filter(col("user_id").eq(user_id));

    let rows: Vec<(String, bool)> = db::union_all([
        db::table("role_permissions")
            .select(["permission"])
            .add_select([db::raw!("false").alias("everything")])
            .filter(col("role_id").is_in(roles.clone())),
        db::table("user_permissions")
            .select(["permission"])
            .add_select([db::raw!("false").alias("everything")])
            .filter(col("user_id").eq(user_id)),
        db::table("roles")
            .select(["name"])
            .add_select([db::raw!("true").alias("everything")])
            .filter(col("is_system").eq(true) & col("id").is_in(roles)),
    ])
    .get()
    .await?;

    let mut held = BTreeSet::new();
    let mut everything = false;

    for (permission, through_system_role) in rows {
        if through_system_role {
            everything = true;
        } else {
            held.insert(permission);
        }
    }

    if everything {
        let catalog = laravel::resolve::<Catalog>().await?;
        held.extend(catalog.names().map(str::to_owned));
    }

    Ok(held)
}
