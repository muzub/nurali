use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("submission_notes", |table| {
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
                .foreign_uuid("author_id")
                .nullable()
                .references("users")
                .column("id")
                .null_on_delete();
            table.string("audience").length(16).default("internal");
            table.text("note").default("");
            table.timestamp("created_at").use_current();

            table.index(["submission_id", "created_at"]);
        })
        .await
}
