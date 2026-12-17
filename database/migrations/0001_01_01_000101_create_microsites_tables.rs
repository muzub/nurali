use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("microsites", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("workspace_id").constrained().cascade_on_delete();
            table.foreign_uuid("project_id").nullable().constrained().null_on_delete();
            table.foreign_uuid("owner_id").references("users").column("id").cascade_on_delete();
            table.string("title").length(160);
            table.text("description").default("");
            table.string("slug").length(100).default("");
            table.string("status").length(32).default("Draft");
            table.string("color").length(32).default("#0f7a4f");
            table.integer("revision").default(1);
            table.timestamps();
            table.timestamp("deleted_at").nullable();

            table.index(["workspace_id", "status"]);
        })
        .await?;

    tx.schema()
        .create("microsite_drafts", |table| {
            table
                .foreign_uuid("microsite_id")
                .primary()
                .constrained()
                .cascade_on_delete();
            table.jsonb("content").default("{}");
            table.integer("revision").default(1);
            table.foreign_uuid("updated_by").nullable().references("users").column("id").null_on_delete();
            table.timestamp("updated_at").use_current();
        })
        .await?;

    tx.schema()
        .create("microsite_published_versions", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("microsite_id").constrained().cascade_on_delete();
            table.integer("version");
            table.string("title").length(160);
            table.text("description").default("");
            table.string("slug").length(100);
            table.jsonb("content_snapshot").default("{}");
            table.foreign_uuid("published_by").nullable().references("users").column("id").null_on_delete();
            table.timestamp("published_at").use_current();
            table.string("status").length(16).default("active");

            table.unique(["microsite_id", "version"]);
            table.index(["slug", "status"]);
        })
        .await?;

    tx.query(
        "CREATE UNIQUE INDEX uq_microsite_published_active_slug
         ON microsite_published_versions (slug) WHERE status = 'active'",
    )
    .statement()
    .await?;

    Ok(())
}
