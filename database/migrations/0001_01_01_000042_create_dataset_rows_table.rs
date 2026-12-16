use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("dataset_rows", |table| {
            table.id();
            table.foreign_uuid("version_id").references("dataset_versions").column("id").cascade_on_delete();
            table.text("key_value");
            table.jsonb("data").default("{}");

            table.index(["version_id", "key_value"]);
        })
        .await
}
