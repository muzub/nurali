use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("workspaces", |table| {
            table.jsonb("ticket_sla_calendar").nullable();
        })
        .await?;

    tx.schema()
        .alter("submissions", |table| {
            table.timestamp("sla_escalated_at").nullable();
        })
        .await
}
