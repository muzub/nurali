use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("workspaces", |table| {
            table.uuid("id").primary();
            table.string("name").length(255);
            table.string("slug").length(100).unique();
            table.string("default_role_id").length(64).nullable().default("content_editor");
            table.string("timezone").length(64).default("Asia/Jakarta");
            table.timestamps();
        })
        .await
}
