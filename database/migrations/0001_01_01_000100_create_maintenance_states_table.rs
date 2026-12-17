use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("maintenance_states", |table| {
            table.string("key").length(100).primary();
            table.string("scope").length(16);
            table
                .foreign_uuid("workspace_id")
                .nullable()
                .references("workspaces")
                .column("id")
                .cascade_on_delete();
            table.string("status").length(16).default("off");
            table.string("message").length(255).default("");
            table.big_integer("revision").default(0);
            table
                .foreign_uuid("updated_by")
                .nullable()
                .references("users")
                .column("id")
                .null_on_delete();
            table.timestamp("updated_at").use_current();

            table.index("workspace_id");
        })
        .await
}
