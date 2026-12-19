use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("lookup_email_challenges", |table| {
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
            table.integer("page_version");
            table.text("field_id");
            table.text("key_digest");
            table.text("code_digest");
            table.integer("attempts").default(0);
            table.timestamp("expires_at");
            table.timestamp("used_at").nullable();
            table.timestamp("created_at").use_current();

            table
                .index("expires_at")
                .name("lookup_email_challenges_expiry");
        })
        .await
}
