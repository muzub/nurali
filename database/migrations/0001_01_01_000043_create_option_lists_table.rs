use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("option_lists", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("workspace_id").constrained().cascade_on_delete();
            table.uuid("project_id");
            table.string("name").length(255);
            table.jsonb("options").default("[]");
            table.jsonb("publication").default("{}");
            table.timestamps();

            table.index("workspace_id");
        })
        .await
}
