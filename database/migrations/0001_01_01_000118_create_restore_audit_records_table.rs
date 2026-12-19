use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("restore_audit_records", |table| {
            table.uuid("audit_id").primary();
            table.uuid("manifest_id");
            table.string("outcome").length(16);
            table.jsonb("payload");
            table.string("checksum").length(64);
            table.string("signature").length(64);
            table.timestamp("completed_at");
            table.timestamp("persisted_at").use_current();

            table.index("manifest_id");
        })
        .await
}
