use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("microsite_media", |table| {
            table.uuid("id").primary();
            table
                .foreign_uuid("workspace_id")
                .references("workspaces")
                .column("id")
                .cascade_on_delete();
            table
                .foreign_uuid("asset_id")
                .references("microsites")
                .column("id")
                .cascade_on_delete();
            table.string("kind").length(16);
            table.text("original_name").default("");
            table.text("stored_name").default("");
            table.text("mime_type").default("");
            table.big_integer("size_bytes").default(0);
            table.text("storage_path").default("");
            table.timestamp("created_at").use_current();
            table.timestamp("deleted_at").nullable();

            table.index(["asset_id", "deleted_at"]);
            table.index(["workspace_id", "asset_id"]);
        })
        .await
}
