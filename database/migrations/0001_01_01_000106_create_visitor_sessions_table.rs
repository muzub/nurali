use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("visitor_sessions", |table| {
            table.uuid("id").primary();
            table
                .foreign_uuid("workspace_id")
                .references("workspaces")
                .column("id")
                .cascade_on_delete();
            table.string("token_hash").length(64).unique();
            table.string("google_sub").length(255).default("");
            table.string("email").length(320);
            table.string("name").length(255).default("");
            table.string("hosted_domain").length(255).default("");
            table.timestamp("expires_at");
            table.timestamp("created_at").use_current();
            table.timestamp("last_seen_at").use_current();

            table.index("workspace_id");
            table.index(["workspace_id", "email"]);
            table.index("expires_at");
        })
        .await
}
