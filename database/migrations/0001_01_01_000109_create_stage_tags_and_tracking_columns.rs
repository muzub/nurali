use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("asset_drafts", |table| {
            table.big_integer("stage_tags_revision").default(1);
        })
        .await?;

    tx.schema()
        .alter("submissions", |table| {
            table.string("tracking_hash").length(64).nullable();
            table.timestamp("tracking_rotated_at").nullable();
            table.uuid("stage_tag_id").nullable();
            table.index("tracking_hash");
        })
        .await?;

    tx.schema()
        .create("stage_tags", |table| {
            table.uuid("id").primary();
            table
                .foreign_uuid("workspace_id")
                .references("workspaces")
                .column("id")
                .cascade_on_delete();
            table
                .foreign_uuid("asset_id")
                .references("assets")
                .column("id")
                .cascade_on_delete();
            table.string("name").length(64);
            table.string("color").length(16).default("slate");
            table.integer("position");
            table.boolean("active").default(true);
            table.boolean("require_note").default(false);
            table.boolean("pause_sla").default(false);
            table.timestamp("created_at").use_current();
            table.timestamp("updated_at").use_current();

            table.index(["asset_id", "position"]);
            table.index(["workspace_id", "asset_id"]);
        })
        .await
}
