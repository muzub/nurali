use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("submissions", |table| {
            table.uuid("id").primary();
            table
                .foreign_uuid("workspace_id")
                .references("workspaces")
                .column("id")
                .cascade_on_delete();
            table.uuid("project_id");
            table
                .foreign_uuid("asset_id")
                .references("assets")
                .column("id")
                .cascade_on_delete();
            table.integer("version");
            table.string("status").length(64).default("pending");
            table.string("review_stage").length(64).default("received");
            table.big_integer("review_revision").default(1);
            table.text("review_reason").default("");
            table.string("receipt_number").length(64).unique();
            table.string("idempotency_key").length(255).nullable();
            table.string("fingerprint").length(64).default("");
            table.text("unique_key_value").nullable();
            table.jsonb("answers").default("{}");
            table.string("client_ip").length(64).default("");
            table.text("user_agent").default("");
            table.string("ticket_token").length(128).nullable();
            table.boolean("is_sample").default(false);
            table.timestamp("created_at").use_current();
            table.timestamp("updated_at").use_current();
            table.timestamp("anonymized_at").nullable();

            table.index(["asset_id", "created_at"]);
            table.index(["workspace_id", "asset_id"]);
            table
                .unique(["asset_id", "idempotency_key"])
                .name("uq_submissions_asset_idempotency");
            table.index(["asset_id", "unique_key_value"]);
        })
        .await
}
