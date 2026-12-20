use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("response_presentations", |table| {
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
                .foreign_uuid("user_id")
                .references("users")
                .column("id")
                .cascade_on_delete();
            table.big_integer("revision").default(0);
            table.integer("widget_config_version").default(0);
            table.jsonb("settings").default("{}");
            table.timestamp("created_at").use_current();
            table.timestamp("updated_at").use_current();

            table.primary(["workspace_id", "asset_id", "user_id"]);
        })
        .await
}
