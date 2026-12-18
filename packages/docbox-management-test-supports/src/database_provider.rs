use docbox_database_test_supports::{DatabaseContainer, test_database_named};
use docbox_management::database::{DatabaseProvider, DbPool, DbResult};

/// Management [DatabaseProvider] using a database container
pub struct TestDatabaseProvider {
    pub container: DatabaseContainer,
}

impl DatabaseProvider for TestDatabaseProvider {
    async fn connect(&self, database: &str) -> DbResult<DbPool> {
        Ok(test_database_named(&self.container, database).await)
    }
}
