use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("submission_events", |table| {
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
            table.text("action").default("");
            table.text("actor_key").default("");
            table.text("actor_name").default("");
            table.text("old_status").default("");
            table.text("new_status").default("");
            table.jsonb("metadata").default("{}");
            table.timestamp("created_at").use_current();

            table.index(["submission_id", "created_at", "id"]);
            table.index(["workspace_id", "created_at"]);
            table.index(["asset_id", "created_at"]);
        })
        .await
}
