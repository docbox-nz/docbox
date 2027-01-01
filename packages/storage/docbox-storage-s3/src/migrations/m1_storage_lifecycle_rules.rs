use async_trait::async_trait;
use aws_sdk_s3::types::{
    BucketLifecycleConfiguration, LifecycleExpiration, LifecycleRule, LifecycleRuleFilter, Tag,
};
use docbox_storage::StorageLayerError;

use crate::{S3StorageLayer, error::dyn_error, migrations::StorageMigration};

/// m1_storage_lifecycle_rules - Migration to add storage lifecycle rules
/// tags to the storage bucket to allow expiring objects
pub struct Migration;

#[async_trait]
impl StorageMigration for Migration {
    async fn migrate(&self, layer: &S3StorageLayer) -> Result<(), StorageLayerError> {
        let existing_lifecycle_configuration_rules = existing_lifecycle_rules(layer).await?;
        layer
            .client
            .put_bucket_lifecycle_configuration()
            .bucket(&layer.bucket_name)
            .lifecycle_configuration(bucket_lifecycle_configuration(
                existing_lifecycle_configuration_rules,
            ))
            .send()
            .await
            .inspect_err(|error| {
                tracing::error!(?error, "failed to put bucket lifecycle configuration")
            })
            .map_err(dyn_error)?;

        Ok(())
    }
}

// expire: 1d (1 day file expiry rule)
fn expire_1_day_rule() -> LifecycleRule {
    LifecycleRule::builder()
        .id("expire-1d")
        .status(aws_sdk_s3::types::ExpirationStatus::Enabled)
        .filter(
            LifecycleRuleFilter::builder()
                .tag(
                    Tag::builder()
                        .key("expire")
                        .value("1d")
                        .build()
                        .expect("invalid tag"),
                )
                .build(),
        )
        .expiration(LifecycleExpiration::builder().days(1).build())
        .build()
        .expect("invalid lifecycle rule configuration")
}

// expire: 30d (30 day file expiry rule)
fn expire_30_day_rule() -> LifecycleRule {
    LifecycleRule::builder()
        .id("expire-30d")
        .status(aws_sdk_s3::types::ExpirationStatus::Enabled)
        .filter(
            LifecycleRuleFilter::builder()
                .tag(
                    Tag::builder()
                        .key("expire")
                        .value("30d")
                        .build()
                        .expect("invalid tag"),
                )
                .build(),
        )
        .expiration(LifecycleExpiration::builder().days(30).build())
        .build()
        .expect("invalid lifecycle rule configuration")
}

fn bucket_lifecycle_configuration(
    existing_lifecycle_configuration_rules: Option<Vec<LifecycleRule>>,
) -> BucketLifecycleConfiguration {
    BucketLifecycleConfiguration::builder()
        // Copy existing lifecycle rules
        .set_rules(existing_lifecycle_configuration_rules)
        .rules(expire_1_day_rule())
        .rules(expire_30_day_rule())
        .build()
        .expect("invalid lifecycle configuration")
}

async fn existing_lifecycle_rules(
    layer: &S3StorageLayer,
) -> Result<Option<Vec<LifecycleRule>>, StorageLayerError> {
    let error = match layer
        .client
        .get_bucket_lifecycle_configuration()
        .bucket(&layer.bucket_name)
        .send()
        .await
        .inspect_err(|error| {
            tracing::error!(
                ?error,
                "failed to get existing bucket lifecycle configuration"
            )
        }) {
        Ok(value) => return Ok(value.rules),
        Err(err) => err,
    };

    match error.as_service_error() {
        // Tolerate NoSuchLifecycleConfiguration error for buckets that have no rules yet
        Some(error)
            if error
                .meta()
                .code()
                .is_some_and(|code| code == "NoSuchLifecycleConfiguration") =>
        {
            Ok(None)
        }

        _ => Err(dyn_error(error)),
    }
}
