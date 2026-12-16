use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("password_credentials", |table| {
            table.uuid("user_id").primary();
            table.text("password_hash");
            table.timestamp("updated_at").use_current();
            table.foreign("user_id").references("users", ["id"]).cascade_on_delete();
        })
        .await
}
