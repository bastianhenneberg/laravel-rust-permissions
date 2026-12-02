use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("roles", |table| {
            table.id();
            table.string("name").unique();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("role_permissions", |table| {
            table.id();
            table.foreign_id("role_id").constrained().cascade_on_delete();
            table.string("permission");

            table.unique(["role_id", "permission"]);
        })
        .await?;

    tx.schema()
        .create("user_roles", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("role_id").constrained().cascade_on_delete();

            table.unique(["user_id", "role_id"]);
        })
        .await?;

    tx.schema()
        .create("user_permissions", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("permission");

            table.unique(["user_id", "permission"]);
        })
        .await
}
