use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("robots", |table| {
            table.id();
            table.string("name");
        })
        .await?;

    tx.schema()
        .create("robot_roles", |table| {
            table.id();
            table.foreign_id("robot_id").constrained().cascade_on_delete();
            table.foreign_id("role_id").constrained().cascade_on_delete();

            table.unique(["robot_id", "role_id"]);
        })
        .await?;

    tx.schema()
        .create("robot_permissions", |table| {
            table.id();
            table.foreign_id("robot_id").constrained().cascade_on_delete();
            table.string("permission");

            table.unique(["robot_id", "permission"]);
        })
        .await
}
