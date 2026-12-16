use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("audit_events", |table| {
            table.uuid("id").primary();
            table
                .foreign_uuid("workspace_id")
                .references("workspaces")
                .column("id")
                .cascade_on_delete();
            table
                .foreign_uuid("user_id")
                .nullable()
                .references("users")
                .column("id")
                .null_on_delete();
            table.text("action");
            table.text("target_type").default("");
            table.text("target_id").default("");
            table.jsonb("metadata").default("{}");
            table.timestamp("created_at").use_current();

            table.index(["workspace_id", "created_at"]);
            table.index(["workspace_id", "action"]);
        })
        .await
}
