use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("asset_drafts", |table| {
            table.jsonb("fields").default("[]");
            table.jsonb("settings").default("{}");
        })
        .await?;

    tx.schema()
        .alter("asset_published_versions", |table| {
            table.jsonb("fields_snapshot").default("[]");
            table.jsonb("settings_snapshot").default("{}");
        })
        .await
}
