use laravel::db::{AnyTransaction, Driver};

// MySQL and MariaDB compare text by the table's collation, by default without case and accents, so "admin" was taken
// by "Admin" and a lookup by name found either. The package tells look-alike names apart itself; the column tells case
// and accents apart, as on PostgreSQL and SQLite, where nothing changes. `utf8mb4_bin` still ignores trailing spaces.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    if !matches!(tx.driver(), Driver::MySql | Driver::MariaDb) {
        return Ok(());
    }

    tx.schema()
        .alter("roles", |table| {
            table.string("name").charset("utf8mb4").collation("utf8mb4_bin").change();
        })
        .await
}
