use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("microsite_drafts", |table| {
            table.boolean("protected").default(false);
            table.text("password_hash").default("");
        })
        .await?;
    tx.schema()
        .alter("microsite_published_versions", |table| {
            table.boolean("protected").default(false);
            table.text("password_hash").default("");
        })
        .await
}
