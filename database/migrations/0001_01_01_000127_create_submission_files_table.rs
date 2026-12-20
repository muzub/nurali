use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("submission_files", |table| {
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
            table.foreign_uuid("submission_id").nullable();
            table.string("field_id").length(64).default("");
            table.text("original_name").default("");
            table.text("stored_name").default("");
            table.big_integer("file_size").default(0);
            table.text("mime_type").default("application/octet-stream");
            table.text("storage_path").default("");
            table.timestamp("created_at").use_current();
            table.timestamp("deleted_at").nullable();

            table.index(["asset_id", "submission_id"]);
            table.index(["workspace_id", "asset_id"]);
        })
        .await
}
