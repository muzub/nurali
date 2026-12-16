use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("memberships", |table| {
            table.foreign_uuid("workspace_id").constrained().cascade_on_delete();
            table.foreign_uuid("user_id").constrained().cascade_on_delete();
            table.string("role_id").length(64);
            table.boolean("is_active").default(true);
            table.timestamp("joined_at").use_current();
            table.primary(["workspace_id", "user_id"]);
            table.foreign("role_id").references("roles", ["id"]);
            table.index("user_id");
        })
        .await
}
