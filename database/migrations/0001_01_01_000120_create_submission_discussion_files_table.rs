use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("submission_discussion_files", |table| {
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
            table
                .foreign_uuid("message_id")
                .nullable()
                .references("submission_discussion_messages")
                .column("id")
                .cascade_on_delete();
            table
                .foreign_uuid("uploaded_by_user_id")
                .nullable()
                .references("users")
                .column("id")
                .null_on_delete();
            table.text("original_filename").default("");
            table.big_integer("file_size").default(0);
            table.string("mime_type").length(128).default("application/octet-stream");
            table.text("storage_path").default("");
            table.timestamp("created_at").use_current();

            table.index(["submission_id", "created_at"]);
            table.index("message_id");
        })
        .await
}
