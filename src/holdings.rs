//! The permissions each user holds, remembered for the rest of the current request.

use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex, PoisonError};

use crate::role::RolePermission;
use crate::user::{UserPermission, UserRole};

pub(crate) type Held = Arc<BTreeSet<String>>;

type Remembered = Arc<Mutex<HashMap<i64, Held>>>;

pub(crate) async fn of(user_id: i64) -> laravel::Result<Held> {
    let remembered = remembered().await;

    if let Some(held) = lock(&remembered).get(&user_id) {
        return Ok(held.clone());
    }

    let held = Arc::new(load(user_id).await?);
    lock(&remembered).insert(user_id, held.clone());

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

async fn load(user_id: i64) -> laravel::Result<BTreeSet<String>> {
    let roles = UserRole::query()
        .filter(UserRole::user_id.eq(user_id))
        .select_column(UserRole::role_id);

    let through_roles = RolePermission::query()
        .filter(RolePermission::role_id.is_in(roles))
        .pluck(RolePermission::permission)
        .await?;
    let direct = UserPermission::query()
        .filter(UserPermission::user_id.eq(user_id))
        .pluck(UserPermission::permission)
        .await?;

    Ok(through_roles.into_iter().chain(direct).collect())
}
