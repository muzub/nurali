// Mirrors the audit DTOs in `src/dto/` (backend).
export interface AuditEvent {
    id: string;
    workspace_id: string;
    actor_name?: string | null;
    actor_email?: string | null;
    user_id?: string | null;
    action: string;
    target_type: string;
    target_id: string;
    metadata: Record<string, unknown>;
    created_at: string;
}

export interface AuditIndexProps {
    audit_events?: AuditEvent[];
}
