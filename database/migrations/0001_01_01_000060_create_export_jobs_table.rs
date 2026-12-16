use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("export_jobs", |table| {
            table.uuid("id").primary();
            table
                .foreign_uuid("workspace_id")
                .references("workspaces")
                .column("id")
                .cascade_on_delete();
            table.foreign_uuid("project_id").nullable();
            table
                .foreign_uuid("asset_id")
                .references("assets")
                .column("id")
                .cascade_on_delete();
            table
                .foreign_uuid("requester_id")
                .references("users")
                .column("id")
                .cascade_on_delete();
            table.string("format").length(16);
            table.string("status").length(32).default("queued");
            table.string("download_token").length(64).nullable().unique();
            table.text("storage_path").default("");
            table.text("file_name");
            table.big_integer("file_size").default(0);
            table.integer("row_count").default(0);
            table.text("error_message").default("");
            table.timestamp("expires_at");
            table.timestamp("created_at").use_current();
            table.timestamp("updated_at").use_current();
            table.text("status_filter").default("");
            table.timestamp("date_from").nullable();
            table.timestamp("date_to").nullable();
            table.boolean("include_sensitive").default(false);
            table.jsonb("fields_snapshot").default("[]");

            table.index(["workspace_id", "asset_id", "created_at"]);
            table.index(["status"]);
            table.index(["requester_id", "status"]);
        })
        .await
}
