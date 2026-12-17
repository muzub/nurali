use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("workspace_notification_settings", |table| {
            table
                .foreign_uuid("workspace_id")
                .primary()
                .references("workspaces")
                .column("id")
                .cascade_on_delete();
            table.boolean("officer_notifications_enabled").default(false);
            table.boolean("respondent_receipt_enabled").default(false);
            table.boolean("review_notifications_enabled").default(false);
            table.text("officer_recipients").default("");
            table.timestamp("updated_at").use_current();
            table
                .foreign_uuid("updated_by")
                .nullable()
                .references("users")
                .column("id")
                .null_on_delete();
        })
        .await
}
