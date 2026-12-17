// Mirrors the email settings, automatic notification settings & outbox DTOs in `src/dto/` (backend).
export interface EmailSettings {
    mailer: string;
    from_address: string;
    from_name: string;
    queue_connection: string;
}

export interface NotificationSettings {
    officer_notifications_enabled: boolean;
    respondent_receipt_enabled: boolean;
    review_notifications_enabled: boolean;
    officer_recipients: string;
    telegram_enabled: boolean;
    telegram_chat_id: string;
    telegram_message_thread_id: number | null;
    telegram_bot_token_set: boolean;
    whatsapp_enabled: boolean;
    whatsapp_gateway_url: string;
    whatsapp_target: string;
    whatsapp_api_key_set: boolean;
}

export interface EmailOutboxItem {
    id: string;
    purpose: string;
    recipient: string;
    subject: string;
    status: string;
    attempts: number;
    last_error: string | null;
    created_at: string;
    sent_at: string | null;
}
