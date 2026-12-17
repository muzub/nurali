use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query(
        "CREATE UNIQUE INDEX uq_asset_published_active_slug
         ON asset_published_versions (slug) WHERE status = 'active'",
    )
    .statement()
    .await?;

    tx.query(
        "CREATE UNIQUE INDEX uq_submissions_asset_unique_key
         ON submissions (asset_id, unique_key_value) WHERE unique_key_value IS NOT NULL",
    )
    .statement()
    .await?;

    Ok(())
}
