use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("project_memberships", |table| {
            table.foreign_uuid("project_id").constrained().cascade_on_delete();
            table.foreign_uuid("user_id").constrained().cascade_on_delete();
            table.foreign_uuid("workspace_id").constrained().cascade_on_delete();
            table.timestamp("assigned_at").use_current();

            table.primary(["project_id", "user_id"]);
            table.index(["workspace_id", "user_id"]);
        })
        .await
}
