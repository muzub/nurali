use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("governance_snapshots", |table| {
            table.uuid("id").primary();
            table
                .foreign_uuid("workspace_id")
                .references("workspaces")
                .column("id")
                .cascade_on_delete();
            table
                .foreign_uuid("created_by")
                .nullable()
                .references("users")
                .column("id")
                .null_on_delete();
            table.text("creator_name").default("");
            table.string("kind").length(32).default("manual");
            table.string("format").length(16).default("sql");
            table.text("filename");
            table.big_integer("size_bytes").default(0);
            table.integer("table_count").default(0);
            table.big_integer("record_count").default(0);
            table.string("sha256").length(64).default("");
            table.string("status").length(32).default("completed");
            table.text("notes").default("");
            table.text("payload_enc").default("");
            table.timestamp("created_at").use_current();

            table.index(["workspace_id", "created_at"]);
        })
        .await
}
