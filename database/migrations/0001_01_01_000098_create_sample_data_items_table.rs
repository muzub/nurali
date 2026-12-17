use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("sample_data_items", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("workspace_id").constrained().cascade_on_delete();
            table.string("entity_type").length(32);
            table.uuid("entity_id");
            table.string("label").length(255).default("");
            table.timestamp("created_at").use_current();

            table
                .unique(["workspace_id", "entity_type", "entity_id"])
                .name("uq_sample_data_items_entity");
            table.index("workspace_id");
        })
        .await
}
