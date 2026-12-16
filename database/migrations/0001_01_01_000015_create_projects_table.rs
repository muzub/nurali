use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("projects", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("workspace_id").constrained().cascade_on_delete();
            table.string("name").length(255);
            table.text("description").default("");
            table.string("color").length(32).default("#10b981");
            table.boolean("is_archived").default(false);
            table.timestamps();

            table.unique(["id", "workspace_id"]).name("projects_id_workspace_unique");
            table.index("workspace_id");
        })
        .await
}
