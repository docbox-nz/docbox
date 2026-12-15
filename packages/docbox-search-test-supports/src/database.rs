use docbox_database::{
    DbPool,
    migrations::apply_tenant_migrations,
    models::tenant::{CreateTenant, Tenant},
    sqlx::types::Uuid,
};
use docbox_database_test_supports::{
    DatabaseContainer, test_database, test_database_container, test_root_db,
};
use docbox_search::{DatabaseSearchIndex, TenantSearchIndex};

pub struct TestSearchTenant {
    pub tenant: Tenant,
    //
    pub root_db: DbPool,
    pub root_db_container: DatabaseContainer,
    //
    pub tenant_db: DbPool,
    pub tenant_db_container: DatabaseContainer,
}

pub async fn create_test_search_tenant() -> TestSearchTenant {
    // Initialize root database
    let (root_db, root_db_container) = test_root_db().await;

    // Initialize test tenant
    let tenant_id = Uuid::new_v4();
    let tenant = Tenant::create(
        &root_db,
        CreateTenant {
            id: tenant_id,
            name: "test".to_string(),
            db_name: "test".to_string(),
            db_secret_name: Some("test".to_string()),
            db_iam_user_name: None,
            s3_name: "test".to_string(),
            os_index_name: "test".to_string(),
            env: "Development".to_string(),
            event_queue_url: None,
        },
    )
    .await
    .unwrap();

    // Create tenant database
    let tenant_db_container = test_database_container().await;
    let tenant_db = test_database(&tenant_db_container).await;

    // Apply tenant migrations properly
    {
        let mut root_trans = root_db.begin().await.unwrap();
        let mut trans = tenant_db.begin().await.unwrap();
        apply_tenant_migrations(&mut root_trans, &mut trans, &tenant, None)
            .await
            .unwrap();
        trans.commit().await.unwrap();
        root_trans.commit().await.unwrap();
    }

    TestSearchTenant {
        tenant,
        root_db,
        root_db_container,
        tenant_db,
        tenant_db_container,
    }
}

pub async fn create_search_index_database(test_tenant: &TestSearchTenant) -> TenantSearchIndex {
    // Create search index
    let search = TenantSearchIndex::Database(DatabaseSearchIndex::from_pool(
        test_tenant.tenant_db.clone(),
    ));
    search.create_index().await.unwrap();

    // Apply search migrations
    {
        let mut root_trans = test_tenant.root_db.begin().await.unwrap();
        let mut trans = test_tenant.tenant_db.begin().await.unwrap();

        search
            .apply_migrations(&test_tenant.tenant, &mut root_trans, &mut trans, None)
            .await
            .unwrap();

        trans.commit().await.unwrap();
        root_trans.commit().await.unwrap();
    }

    search
}
