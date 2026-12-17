use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("report_grants", |table| {
            table.uuid("id").primary();
            table
                .foreign_uuid("workspace_id")
                .references("workspaces")
                .column("id")
                .cascade_on_delete();
            table
                .foreign_uuid("project_id")
                .references("projects")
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
            table.timestamp("expires_at");
            table.timestamp("revoked_at").nullable();
            table
                .foreign_uuid("created_by")
                .nullable()
                .references("users")
                .column("id")
                .null_on_delete();
            table.timestamp("created_at").use_current();

            table.index("workspace_id");
            table.index("asset_id");
            table.index("submission_id");
        })
        .await
}
