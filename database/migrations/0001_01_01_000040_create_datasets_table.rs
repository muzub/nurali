use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("datasets", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("workspace_id").constrained().cascade_on_delete();
            table.uuid("project_id");
            table.string("title").length(255);
            table.text("description").default("");
            table.string("key_column").length(200);
            table.jsonb("columns").default("[]");
            table.integer("version").default(1);
            table.boolean("archived").default(false);
            table.integer("row_count").default(0);
            table.foreign_uuid("created_by").nullable().references("users").column("id").null_on_delete();
            table.timestamps();

            table.index("workspace_id");
            table.index(["workspace_id", "archived"]);
        })
        .await
}
