use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("workspaces", |table| {
            table.jsonb("document_settings").default("{}");
        })
        .await
}
