use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("document_templates", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("workspace_id").constrained().cascade_on_delete();
            table.foreign_uuid("asset_id").constrained().cascade_on_delete();
            table
                .foreign_uuid("owner_id")
                .nullable()
                .references("users")
                .column("id")
                .null_on_delete();
            table.string("name").length(200);
            table.string("purpose").length(32).default("");
            table.boolean("is_default").default(false);
            table.boolean("is_active").default(true);
            table.integer("priority").default(100);
            table.jsonb("match_rule").nullable();
            table.string("page_size").length(8).default("A4");
            table.string("font_family").length(64).default("Times New Roman");
            table.integer("font_size_pt").default(12);
            table.jsonb("margins_mm").default("{}");
            table.string("default_number_pattern").length(120).default("{seq}/DOC/{year}");
            table.jsonb("letterhead").default("{}");
            table.string("letterhead_source").length(32).default("");
            table.string("date_locale").length(8).default("");
            table.jsonb("required_fields").default("[]");
            table.jsonb("blocks").default("[]");
            table.integer("revision").default(1);
            table.timestamp("created_at").use_current();
            table.timestamp("updated_at").use_current();
            table.timestamp("deleted_at").nullable();
            table
                .foreign_uuid("deleted_by")
                .nullable()
                .references("users")
                .column("id")
                .null_on_delete();
            table
                .foreign_uuid("updated_by")
                .nullable()
                .references("users")
                .column("id")
                .null_on_delete();

            table.index(["workspace_id", "asset_id"]);
            table.index(["asset_id", "deleted_at"]);
        })
        .await
}
