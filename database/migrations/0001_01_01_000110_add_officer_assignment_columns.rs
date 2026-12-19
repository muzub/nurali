use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("submissions", |table| {
            table.text("assigned_officer_id").nullable();
            table.text("assigned_officer_name").nullable();
            table.text("assigned_officer_email").nullable();
            table.timestamp("assigned_at").nullable();
        })
        .await?;

    tx.schema()
        .alter("assets", |table| {
            table.big_integer("officer_sequence").default(0);
        })
        .await
}
