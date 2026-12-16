use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("users", |table| {
            table.uuid("id").primary();
            table.string("email").length(255).unique();
            table.string("name").length(255);
            table.string("color").length(32).default("#10b981");
            table.boolean("is_active").default(true);
            table.string("phone").length(64).default("");
            table.timestamps();
        })
        .await
}
