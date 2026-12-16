use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("asset_published_versions", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("asset_id").constrained().cascade_on_delete();
            table.integer("version");
            table.string("title").length(255);
            table.text("description").default("");
            table.string("slug").length(64);
            table.jsonb("link_snapshot").default("{}");
            table.foreign_uuid("published_by").nullable().references("users").column("id").null_on_delete();
            table.timestamp("published_at").use_current();
            table.string("status").length(16).default("active");

            table.unique(["asset_id", "version"]);
            table.index(["slug", "status"]);
        })
        .await
}
