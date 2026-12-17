use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("workspace_notification_settings", |table| {
            table.boolean("telegram_enabled").default(false);
            table.text("telegram_bot_token_enc").default("");
            table.string("telegram_chat_id").length(128).default("");
            table.big_integer("telegram_message_thread_id").nullable();
            table.boolean("whatsapp_enabled").default(false);
            table.text("whatsapp_gateway_url").default("");
            table.string("whatsapp_target").length(128).default("");
            table.text("whatsapp_api_key_enc").default("");
        })
        .await
}
