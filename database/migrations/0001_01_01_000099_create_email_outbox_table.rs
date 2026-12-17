use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("email_outbox", |table| {
            table.uuid("id").primary();
            table
                .foreign_uuid("workspace_id")
                .references("workspaces")
                .column("id")
                .cascade_on_delete();
            table
                .foreign_uuid("sender_user_id")
                .nullable()
                .references("users")
                .column("id")
                .null_on_delete();
            table.string("purpose").length(64).default("system");
            table.string("recipient").length(320);
            table.string("subject").length(255);
            table.text("body_html");
            table.text("body_text").default("");
            table.string("status").length(32).default("pending");
            table.integer("attempts").default(0);
            table.text("last_error").nullable();
            table.timestamp("created_at").use_current();
            table.timestamp("updated_at").use_current();
            table.timestamp("sent_at").nullable();

            table.index("status").name("idx_email_outbox_status");
        })
        .await?;

    tx.query(
        "CREATE INDEX idx_email_outbox_workspace_created
         ON email_outbox (workspace_id, created_at DESC)",
    )
    .statement()
    .await?;

    Ok(())
}
