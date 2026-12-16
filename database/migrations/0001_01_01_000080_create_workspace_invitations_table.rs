use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("workspace_invitations", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("workspace_id").constrained().cascade_on_delete();
            table.string("email").length(255);
            table.string("role_id").length(64);
            table.jsonb("project_ids").default("[]");
            table.string("token_hash").length(64).unique();
            table.string("status").length(32).default("pending");
            table
                .foreign_uuid("invited_by")
                .nullable()
                .references("users")
                .column("id")
                .null_on_delete();
            table.timestamp("expires_at");
            table.timestamp("accepted_at").nullable();
            table
                .foreign_uuid("accepted_user_id")
                .nullable()
                .references("users")
                .column("id")
                .null_on_delete();
            table.timestamp("created_at").use_current();
            table.timestamp("updated_at").use_current();

            table.index(["workspace_id", "status"]);
            table.index("email");
            table.index(["workspace_id", "email", "status"]);
        })
        .await
}
