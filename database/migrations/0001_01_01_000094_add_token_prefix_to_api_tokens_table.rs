use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("api_tokens", |table| {
            table.string("token_prefix").length(24).default("");
            table.timestamp("last_used_at").nullable();
            table.index(["workspace_id", "revoked_at"]);
        })
        .await
}
