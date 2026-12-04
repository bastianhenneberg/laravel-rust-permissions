use laravel::db::AnyTransaction;

// The unique key starts with `user_id`, so finding the holders of a role, as a user list filtered by role does,
// needs its own index...
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("user_roles", |table| {
            table.index("role_id");
        })
        .await
}
