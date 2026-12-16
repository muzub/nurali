use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("assets", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("workspace_id").constrained().cascade_on_delete();
            table.foreign_uuid("project_id").nullable().constrained().null_on_delete();
            table.foreign_uuid("owner_id").references("users").column("id").cascade_on_delete();
            table.string("type").length(16).default("link");
            table.string("title").length(255);
            table.text("description").default("");
            table.string("slug").length(64).default("");
            table.string("status").length(16).default("Draft");
            table.string("color").length(32).default("#10b981");
            table.integer("revision").default(1);
            table.big_integer("clicks").default(0);
            table.big_integer("views").default(0);
            table.timestamps();
            table.timestamp("deleted_at").nullable();

            table.index("workspace_id");
            table.index("project_id");
            table.index("status");
        })
        .await
}
