use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("submission_discussion_messages", |table| {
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
            table.uuid("author_user_id").nullable();
            table.text("author_name").default("");
            table.text("role_label").default("");
            table.string("kind").length(32).default("message");
            table.text("body").default("");
            table.jsonb("mentions").default("[]");
            table.jsonb("metadata").default("{}");
            table.string("client_action_id").length(100).nullable();
            table.timestamp("created_at").use_current();

            table.index(["submission_id", "created_at", "id"]);
            table.index(["workspace_id", "submission_id"]);
            table.unique(["submission_id", "author_user_id", "client_action_id"]);
        })
        .await?;

    tx.schema()
        .create("submission_discussion_reads", |table| {
            table
                .foreign_uuid("submission_id")
                .references("submissions")
                .column("id")
                .cascade_on_delete();
            table
                .foreign_uuid("user_id")
                .references("users")
                .column("id")
                .cascade_on_delete();
            table
                .foreign_uuid("workspace_id")
                .references("workspaces")
                .column("id")
                .cascade_on_delete();
            table.timestamp("last_read_at");
            table.primary(["submission_id", "user_id"]);
        })
        .await
}
