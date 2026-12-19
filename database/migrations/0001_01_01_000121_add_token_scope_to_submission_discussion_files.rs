use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("submission_discussion_files", |table| {
            table
                .foreign_uuid("uploaded_by_token_id")
                .nullable()
                .references("submission_discussion_tokens")
                .column("id")
                .null_on_delete();
            table.index("uploaded_by_token_id");
        })
        .await
}
