use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("dataset_versions", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("dataset_id").constrained().cascade_on_delete();
            table.integer("version");
            table.string("key_column").length(200);
            table.jsonb("columns").default("[]");
            table.integer("row_count");
            table.foreign_uuid("created_by").nullable().references("users").column("id").null_on_delete();
            table.timestamp("created_at").use_current();

            table.unique(["dataset_id", "version"]).name("uq_dataset_version");
        })
        .await
}
