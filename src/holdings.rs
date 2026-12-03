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
