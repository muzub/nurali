use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("api_tokens", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("user_id").constrained().cascade_on_delete();
            table.foreign_uuid("workspace_id").constrained().cascade_on_delete();
            table.string("name").length(100);
            table.string("token_hash").length(64).unique();
            table.timestamp("created_at").use_current();
            table.timestamp("expires_at").nullable();
            table.timestamp("revoked_at").nullable();
        })
        .await
}
