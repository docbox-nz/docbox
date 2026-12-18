use docbox_management::{
    core::secrets::{Secret, SecretManager},
    database::models::tenant::Tenant,
    tenant::create_tenant::CreateTenantConfig,
};

/// Asserts the tenant db record matches the config values
pub fn assert_tenant_matches_config(tenant: &Tenant, config: &CreateTenantConfig) {
    assert_eq!(tenant.id, config.id);
    assert_eq!(tenant.name, config.name);
    assert_eq!(tenant.env, config.env);
    assert_eq!(tenant.db_name, config.db_name);
    assert_eq!(tenant.db_secret_name, config.db_secret_name);
    assert_eq!(tenant.db_iam_user_name, None);
    assert_eq!(tenant.s3_name, config.storage_bucket_name);
    assert_eq!(tenant.os_index_name, config.search_index_name);
}

/// Asserts that the secret manager contains the secret for the tenant and that the value matches
async fn assert_tenant_db_user_secret_exists(secrets: &SecretManager, config: &CreateTenantConfig) {
    let secret = secrets
        .get_secret(config.db_secret_name.as_ref().unwrap())
        .await
        .unwrap()
        .unwrap();

    let value = match secret {
        Secret::String(value) => value,
        Secret::Binary(_) => panic!("unexpected binary db user secret"),
    };

    let parsed: serde_json::Value = serde_json::from_str(&value).unwrap();
    let obj = parsed.as_object().expect("user secret was not an object");
    let username = obj
        .get("username")
        .expect("username must be present")
        .as_str()
        .expect("username must be a string");
    let password = obj
        .get("password")
        .expect("password must be present")
        .as_str()
        .expect("password must be a string");

    assert_eq!(username, config.db_role_name);
    assert!(password.len() == 30);
}
