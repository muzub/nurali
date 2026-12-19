use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("action_token_uses", |table| {
            table.uuid("id").primary();
            table.string("token_hash").length(64).unique();
            table.string("action").length(32);
            table
                .foreign_uuid("submission_id")
                .references("submissions")
                .column("id")
                .cascade_on_delete();
            table
                .foreign_uuid("officer_user_id")
                .nullable()
                .references("users")
                .column("id")
                .null_on_delete();
            table.string("officer_name").length(255);
            table.timestamp("used_at").use_current();
            table.string("client_ip").length(45).default("");

            table.index("submission_id");
        })
        .await
}
