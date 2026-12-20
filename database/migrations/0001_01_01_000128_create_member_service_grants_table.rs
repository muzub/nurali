use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("member_service_grants", |table| {
            table.uuid("id").primary();
            table
                .foreign_uuid("workspace_id")
                .references("workspaces")
                .column("id")
                .cascade_on_delete();
            table
                .foreign_uuid("member_id")
                .references("users")
                .column("id")
                .cascade_on_delete();
            table.string("department_code").length(160).default("");
            table.jsonb("service_keys").default("[]");
            table
                .foreign_uuid("created_by")
                .nullable()
                .references("users")
                .column("id")
                .null_on_delete();
            table
                .foreign_uuid("updated_by")
                .nullable()
                .references("users")
                .column("id")
                .null_on_delete();
            table.timestamp("created_at").use_current();
            table.timestamp("updated_at").use_current();
            table.timestamp("revoked_at").nullable();

            table.unique(["workspace_id", "member_id", "department_code"]);
            table.index(["workspace_id", "member_id"]);
        })
        .await
}
