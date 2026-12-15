use docbox_database_test_supports::{DatabaseContainer, test_database_named};
use docbox_management::database::DatabaseProvider;

pub struct TestDatabaseProvider {
    pub container: DatabaseContainer,
}

impl DatabaseProvider for TestDatabaseProvider {
    async fn connect(
        &self,
        database: &str,
    ) -> docbox_core::database::DbResult<docbox_core::database::DbPool> {
        Ok(test_database_named(&self.container, database).await)
    }
}
