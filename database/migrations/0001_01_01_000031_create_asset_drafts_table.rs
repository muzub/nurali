use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("asset_drafts", |table| {
            table.foreign_uuid("asset_id").primary().constrained().cascade_on_delete();
            table.jsonb("link").default("{}");
            table.integer("revision").default(1);
            table.foreign_uuid("updated_by").nullable().references("users").column("id").null_on_delete();
            table.timestamp("updated_at").use_current();
        })
        .await
}
