use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("submissions", |table| {
            table.uuid("review_owner_id").nullable();
        })
        .await?;

    tx.schema()
        .create("submission_clarifications", |table| {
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
            table.string("token_hash").length(64).unique();
            table.string("status").length(32).default("pending");
            table.text("recipient_phone").default("");
            table.text("recipient_name").default("");
            table.uuid("officer_user_id").nullable();
            table.text("officer_name").default("");
            table.text("officer_message").default("");
            table.text("reply_text").default("");
            table.jsonb("reply_file_ids").default("[]");
            table.jsonb("criterion_ids").default("[]");
            table.timestamp("expires_at");
            table.timestamp("submitted_at").nullable();
            table.timestamp("viewed_at").nullable();
            table.timestamp("created_at").use_current();
            table.timestamp("updated_at").use_current();

            table.index(["submission_id", "created_at"]);
            table.index(["asset_id", "status"]);
        })
        .await?;

    tx.schema()
        .create("clarification_files", |table| {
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
                .foreign_uuid("clarification_id")
                .references("submission_clarifications")
                .column("id")
                .cascade_on_delete();
            table.string("kind").length(16).default("reply");
            table.boolean("uploaded_by_public").default(true);
            table.uuid("library_asset_id").nullable();
            table.text("original_filename");
            table.big_integer("file_size");
            table.string("mime_type").length(127);
            table.text("storage_path");
            table.timestamp("created_at").use_current();
            table.timestamp("updated_at").use_current();
            table.timestamp("deleted_at").nullable();

            table.index(["clarification_id", "kind"]);
            table.index(["submission_id", "asset_id"]);
        })
        .await
}
