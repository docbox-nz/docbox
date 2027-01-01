use docbox_database::create::create_database;
use docbox_database::migrations::{
    apply_root_migrations, apply_tenant_migrations, initialize_root_migrations,
};
use docbox_database::models::tenant::Tenant;
use docbox_database::{DatabasePoolCache, DatabasePoolCacheConfig};
use docbox_database::{
    DbPool, PgConnectOptions, PgPoolOptions, migrations::force_apply_tenant_migrations,
};
use testcontainers::{
    ContainerAsync, GenericImage, ImageExt,
    core::{IntoContainerPort, WaitFor},
    runners::AsyncRunner,
};

pub const TEST_DB_NAME: &str = "docbox";
pub const TEST_DB_USER: &str = "docbox";
pub const TEST_DB_PASSWORD: &str = "docbox";

pub struct DatabaseContainer(ContainerAsync<GenericImage>);

pub async fn test_database_container() -> DatabaseContainer {
    DatabaseContainer(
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
            .unwrap(),
    )
}

pub async fn test_database(container: &DatabaseContainer) -> DbPool {
    test_database_named(container, TEST_DB_NAME).await
}

pub async fn test_database_named(container: &DatabaseContainer, db_name: &str) -> DbPool {
    let host_ip = container.0.get_host().await.unwrap();
    let host_port = container.0.get_host_port_ipv4(5432).await.unwrap();

    let options = PgConnectOptions::new()
        .host(&host_ip.to_string())
        .port(host_port)
        .username(TEST_DB_USER)
        .password(TEST_DB_PASSWORD)
        .database(db_name)
        .ssl_mode(docbox_database::sqlx::postgres::PgSslMode::Disable);

    PgPoolOptions::new().connect_with(options).await.unwrap()
}

pub async fn test_database_pool_config(
    container: &DatabaseContainer,
    root_secret_name: String,
) -> DatabasePoolCacheConfig {
    let host_ip = container.0.get_host().await.unwrap();
    let host_port = container.0.get_host_port_ipv4(5432).await.unwrap();
    DatabasePoolCacheConfig {
        host: host_ip.to_string(),
        port: host_port,
        root_secret_name: Some(root_secret_name),
        ..Default::default()
    }
}

/// Testing utility to create and setup a database for a tenant to use in tests that
/// require database access
///
/// Requires that the test runner have docker available to launch the postgres
/// container that will be used
pub async fn test_tenant_database(container: &DatabaseContainer) -> DbPool {
    let db = test_database(container).await;
    let mut trans = db.begin().await.unwrap();
    force_apply_tenant_migrations(&mut trans, None)
        .await
        .unwrap();
    trans.commit().await.unwrap();
    db
}

/// The same as test_tenant_database except it ensures the root database is setup
/// and applies the migrations onto the root database as well as creating the tenant
/// within the root database, required by some more comprehensive tests
pub async fn test_create_tenant_database(db: &DatabasePoolCache, tenant: &Tenant) -> DbPool {
    // Construct the tenant database
    let root_db = db.get_root_pool().await.unwrap();
    create_database(&root_db, &tenant.db_name).await.unwrap();

    // Connect to and migrate the tenant database
    let tenant_db = db.get_tenant_pool(tenant).await.unwrap();
    let mut root_trans = root_db.begin().await.unwrap();
    let mut trans = tenant_db.begin().await.unwrap();
    apply_tenant_migrations(&mut root_trans, &mut trans, tenant, None)
        .await
        .unwrap();
    trans.commit().await.unwrap();
    root_trans.commit().await.unwrap();

    tenant_db
}

/// Initializes the root database within the provided db
pub async fn init_test_root_database(db: &DbPool) {
    initialize_root_migrations(db).await.unwrap();
    let mut trans = db.begin().await.unwrap();
    apply_root_migrations(&mut trans, None).await.unwrap();
    trans.commit().await.unwrap();
}

/// Testing utility to create and setup a database for the root to use in tests that
/// require database access
///
/// Requires that the test runner have docker available to launch the postgres
/// container that will be used
pub async fn test_root_database(container: &DatabaseContainer) -> DbPool {
    let db = test_database(container).await;
    init_test_root_database(&db).await;
    db
}

/// Creates a test tenant level database
pub async fn test_tenant_db() -> (DbPool, DatabaseContainer) {
    let db_container = test_database_container().await;
    let db = test_tenant_database(&db_container).await;

    (db, db_container)
}

/// Creates a test root level database
pub async fn test_root_db() -> (DbPool, DatabaseContainer) {
    let db_container = test_database_container().await;
    let db = test_root_database(&db_container).await;

    (db, db_container)
}
