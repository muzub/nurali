use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("traffic_events", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("workspace_id").constrained().cascade_on_delete();
            table.foreign_uuid("project_id").nullable().constrained().null_on_delete();
            table.foreign_uuid("asset_id").constrained().cascade_on_delete();
            table.string("event_type").length(16);
            table.text("target_url").default("");
            table.string("block_id").length(64).default("");
            table.string("channel").length(128).default("direct");
            table.string("device").length(16).default("Desktop");
            table.string("browser").length(64).default("Unknown");
            table.string("os").length(64).default("Unknown");
            table.text("referrer").default("");
            table.string("ip_hash").length(64).default("");
            table.string("source").length(16).default("real");
            table.timestamp("created_at").use_current();

            table.index(["asset_id", "created_at"]);
            table.index("created_at");
        })
        .await
}
