use docbox_database::migrations::{apply_root_migrations, initialize_root_migrations};
use docbox_database::{
    DbPool, PgConnectOptions, PgPoolOptions, migrations::force_apply_tenant_migrations,
};
use testcontainers::{
    ContainerAsync, GenericImage, ImageExt,
    core::{IntoContainerPort, WaitFor},
    runners::AsyncRunner,
};

pub const TEST_DB_NAME: &str = "docbox_test";
const TEST_DB_USER: &str = "docbox";
const TEST_DB_PASSWORD: &str = "docbox";

pub async fn test_database_container() -> ContainerAsync<GenericImage> {
    GenericImage::new("postgres", "18.1-alpine")
        .with_exposed_port(5432.tcp())
        .with_wait_for(WaitFor::message_on_stderr(
            "database system is ready to accept connections",
        ))
        .with_wait_for(WaitFor::message_on_stdout(
            "database system is ready to accept connections",
        ))
        .with_env_var("POSTGRES_DB", TEST_DB_NAME)
        .with_env_var("POSTGRES_USER", TEST_DB_USER)
        .with_env_var("POSTGRES_PASSWORD", TEST_DB_PASSWORD)
        .start()
        .await
        .unwrap()
}

#[allow(dead_code)]
pub async fn test_database(container: &ContainerAsync<GenericImage>) -> DbPool {
    test_database_named(container, TEST_DB_NAME).await
}

#[allow(dead_code)]
pub async fn test_database_named(
    container: &ContainerAsync<GenericImage>,
    db_name: &str,
) -> DbPool {
    let host_ip = container.get_host().await.unwrap();
    let host_port = container.get_host_port_ipv4(5432).await.unwrap();

    let options = PgConnectOptions::new()
        .host(&host_ip.to_string())
        .port(host_port)
        .username(TEST_DB_USER)
        .password(TEST_DB_PASSWORD)
        .database(db_name)
        .ssl_mode(docbox_database::sqlx::postgres::PgSslMode::Disable);

    PgPoolOptions::new().connect_with(options).await.unwrap()
}

/// Testing utility to create and setup a database for a tenant to use in tests that
/// require database access
///
/// Requires that the test runner have docker available to launch the postgres
/// container that will be used
///
/// Marked with #[allow(dead_code)] as it is used by tests but
/// rustc doesn't believe us
#[allow(dead_code)]
pub async fn test_tenant_database(container: &ContainerAsync<GenericImage>) -> DbPool {
    let db = test_database(container).await;
    let mut trans = db.begin().await.unwrap();
    force_apply_tenant_migrations(&mut trans, None)
        .await
        .unwrap();
    trans.commit().await.unwrap();
    db
}

/// Testing utility to create and setup a database for the root to use in tests that
/// require database access
///
/// Requires that the test runner have docker available to launch the postgres
/// container that will be used
///
/// Marked with #[allow(dead_code)] as it is used by tests but
/// rustc doesn't believe us
#[allow(dead_code)]
pub async fn test_root_database(container: &ContainerAsync<GenericImage>) -> DbPool {
    let db = test_database(container).await;

    initialize_root_migrations(&db).await.unwrap();

    let mut trans = db.begin().await.unwrap();
    apply_root_migrations(&mut trans, None).await.unwrap();
    trans.commit().await.unwrap();
    db
}

/// Creates a test tenant level database
#[allow(dead_code)]
pub async fn test_tenant_db() -> (DbPool, ContainerAsync<GenericImage>) {
    let db_container = test_database_container().await;
    let db = test_tenant_database(&db_container).await;

    (db, db_container)
}

/// Creates a test root level database
#[allow(dead_code)]
pub async fn test_root_db() -> (DbPool, ContainerAsync<GenericImage>) {
    let db_container: ContainerAsync<GenericImage> = test_database_container().await;
    let db = test_root_database(&db_container).await;

    (db, db_container)
}
