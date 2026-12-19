use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("submission_discussion_tokens", |table| {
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
            table.text("page_officer_id");
            table.text("officer_name").default("");
            table.text("officer_email").default("");
            table.string("token_hash").length(64).unique();
            table.text("token_enc").default("");
            table.timestamp("expires_at");
            table.timestamp("revoked_at").nullable();
            table.string("session_hash").length(64).nullable();
            table.timestamp("session_expires_at").nullable();
            table.timestamp("last_exchanged_at").nullable();
            table.timestamp("last_used_at").nullable();
            table.timestamp("created_at").use_current();
            table.timestamp("updated_at").use_current();

            table.index(["submission_id", "page_officer_id"]);
            table.index(["session_hash"]);
        })
        .await
}
