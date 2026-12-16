use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("workspace_features", |table| {
            table.foreign_uuid("workspace_id").constrained().cascade_on_delete();
            table.string("feature_key").length(64);
            table.boolean("is_enabled").default(true);
            table.timestamp("updated_at").use_current();
            table.primary(["workspace_id", "feature_key"]);
        })
        .await
}
