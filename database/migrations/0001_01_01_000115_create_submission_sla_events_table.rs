use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("submission_sla_events", |table| {
            table.uuid("id").primary();
            table
                .foreign_uuid("workspace_id")
                .references("workspaces")
                .column("id")
                .cascade_on_delete();
            table
                .foreign_uuid("asset_id")
                .references("assets")
                .column("id")
                .cascade_on_delete();
            table
                .foreign_uuid("submission_id")
                .references("submissions")
                .column("id")
                .cascade_on_delete();
            table.string("sla_mode").length(16).default("running");
            table.timestamp("sla_until").nullable();
            table.timestamp("created_at").use_current();

            table.index(["submission_id", "created_at", "id"]);
            table.index(["workspace_id", "submission_id"]);
        })
        .await
}
