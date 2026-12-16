use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("roles", |table| {
            table.string("id").length(64).primary();
            table.string("name").length(100);
            table.text("description").default("");
            table.boolean("is_builtin").default(true);
            table.foreign_uuid("workspace_id").nullable().constrained().cascade_on_delete();
        })
        .await
}
