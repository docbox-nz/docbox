use docbox_database::create::{
    check_database_exists, check_database_role_exists, check_database_table_exists,
    create_database, create_restricted_role, create_restricted_role_aws_iam, delete_database,
    delete_role, make_role_iam_only,
};
use docbox_database_test_supports::database::{TEST_DB_NAME, test_database_named, test_root_db};
use sqlx::AssertSqlSafe;

/// Tests that a database can be created
#[tokio::test]
async fn test_create_database() {
    let (db, _db_container) = test_root_db().await;
    create_database(&db, "test_database").await.unwrap();
}

/// Tests that a invalid database name is rejected
#[tokio::test]
async fn test_create_database_invalid_name_blocked() {
    let (db, _db_container) = test_root_db().await;
    create_database(&db, "test_database\0").await.unwrap_err();
}

/// Tests that a database can be checked to see if it exists
#[tokio::test]
async fn test_check_database_exists() {
    let (db, _db_container) = test_root_db().await;

    let db_name = "test_database";

    let exists = check_database_exists(&db, db_name).await.unwrap();
    assert!(!exists);

    create_database(&db, db_name).await.unwrap();

    let exists = check_database_exists(&db, db_name).await.unwrap();
    assert!(exists);
}

/// Tests that a database can be checked to see if it exists
#[tokio::test]
async fn test_check_database_table_exists() {
    let (db, _db_container) = test_root_db().await;

    let exists = check_database_table_exists(&db, "test_table")
        .await
        .unwrap();
    assert!(!exists);

    sqlx::query(AssertSqlSafe("CREATE TABLE test_table ();"))
        .execute(&db)
        .await
        .unwrap();

    let exists = check_database_table_exists(&db, "test_table")
        .await
        .unwrap();
    assert!(exists);
}

/// Tests that a database role existence can be checked
#[tokio::test]
async fn test_check_database_role_exists() {
    let (db, _db_container) = test_root_db().await;
    let role_name = "test_database";

    let exists = check_database_role_exists(&db, role_name).await.unwrap();
    assert!(!exists);

    create_restricted_role(&db, TEST_DB_NAME, role_name, "123")
        .await
        .unwrap();

    let exists = check_database_role_exists(&db, role_name).await.unwrap();
    assert!(exists);
}

/// Tests that a database can be deleted
#[tokio::test]
async fn test_delete_database() {
    let (db, _db_container) = test_root_db().await;

    let db_name = "test_database";
    create_database(&db, db_name).await.unwrap();
    delete_database(&db, db_name).await.unwrap();
    let exists = check_database_exists(&db, db_name).await.unwrap();
    assert!(!exists);
}

/// Tests that a restricted database role can be created
#[tokio::test]
async fn test_create_restricted_role() {
    let (db, _db_container) = test_root_db().await;
    let role_name = "test_database";

    create_restricted_role(&db, TEST_DB_NAME, role_name, "123")
        .await
        .unwrap();

    let exists = check_database_role_exists(&db, role_name).await.unwrap();
    assert!(exists);
}

/// Tests that a restricted database role can be created
#[tokio::test]
async fn test_make_role_iam_only() {
    let (db, _db_container) = test_root_db().await;
    let role_name = "test_database";

    // Stub rds_iam role for compatibility
    sqlx::query(AssertSqlSafe("CREATE ROLE rds_iam NOLOGIN;"))
        .execute(&db)
        .await
        .unwrap();

    create_restricted_role(&db, TEST_DB_NAME, role_name, "123")
        .await
        .unwrap();

    make_role_iam_only(&db, role_name).await.unwrap();
}

/// Tests that a restricted database role can be created
#[tokio::test]
async fn test_create_restricted_role_aws_iam() {
    let (db, _db_container) = test_root_db().await;
    let role_name = "test_database";

    // Stub rds_iam role for compatibility
    sqlx::query(AssertSqlSafe("CREATE ROLE rds_iam NOLOGIN;"))
        .execute(&db)
        .await
        .unwrap();

    create_restricted_role_aws_iam(&db, TEST_DB_NAME, role_name)
        .await
        .unwrap();

    let exists = check_database_role_exists(&db, role_name).await.unwrap();
    assert!(exists);
}

/// Tests that a database role can be deleted
#[tokio::test]
async fn test_delete_role() {
    let (root_db, db_container) = test_root_db().await;

    let db_name = "test_delete_role_db";
    let role_name = "test_database";

    // Must create a separate database for this test so our delete is not blocked
    create_database(&root_db, db_name).await.unwrap();
    let db = test_database_named(&db_container, db_name).await;

    create_restricted_role(&db, db_name, role_name, "123")
        .await
        .unwrap();

    // Drop the temp db handle
    drop(db);

    // Delete the temp database before our role so it doesn't block it due to objects depending on it
    delete_database(&root_db, db_name).await.unwrap();

    delete_role(&root_db, role_name).await.unwrap();
    let exists = check_database_role_exists(&root_db, role_name)
        .await
        .unwrap();
    assert!(!exists);
}
