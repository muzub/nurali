use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("library_assets", |table| {
            table.text("description").default("");
            table.text("alt_text").default("");
            table.string("folder").length(255).default("");
            table.jsonb("tags").default("[]");
            table.string("visibility").length(32).default("private");
            table.boolean("allow_download").default(true);
            table.string("slug").length(120).nullable();
            table.text("password_hash").nullable();
            table.timestamp("expires_at").nullable();
            table.big_integer("max_downloads").nullable();
            table.big_integer("download_count").default(0);
            table.big_integer("view_count").default(0);
            table.string("scan_status").length(32).default("clean");
            table.integer("revision").default(1);
            table.integer("version").default(1);
        })
        .await?;

    tx.schema()
        .create("library_asset_shares", |table| {
            table.uuid("id").primary();
            table
                .foreign_uuid("workspace_id")
                .references("workspaces")
                .column("id")
                .cascade_on_delete();
            table
                .foreign_uuid("file_asset_id")
                .references("library_assets")
                .column("id")
                .cascade_on_delete();
            table.string("principal_type").length(16);
            table.string("principal_id").length(128);
            table.string("access_level").length(16);
            table
                .foreign_uuid("granted_by")
                .nullable()
                .references("users")
                .column("id")
                .null_on_delete();
            table.timestamp("expires_at").nullable();
            table.timestamp("created_at").use_current();

            table
                .unique(["file_asset_id", "principal_type", "principal_id"])
                .name("uq_library_asset_share_principal");
            table.index("workspace_id");
            table.index("file_asset_id");
        })
        .await?;

    tx.query(
        "CREATE UNIQUE INDEX uq_library_assets_public_slug
         ON library_assets (slug) WHERE slug IS NOT NULL AND deleted_at IS NULL",
    )
    .statement()
    .await?;

    Ok(())
}
