use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("role_permissions", |table| {
            table.string("role_id").length(64);
            table.string("permission").length(64);
            table.primary(["role_id", "permission"]);
            table.foreign("role_id").references("roles", ["id"]).cascade_on_delete();
        })
        .await
}
