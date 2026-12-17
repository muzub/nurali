// Mirrors the email settings & outbox DTOs in `src/dto/` (backend).
export interface EmailSettings {
    mailer: string;
    from_address: string;
    from_name: string;
    queue_connection: string;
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
