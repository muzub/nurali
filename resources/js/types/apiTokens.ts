// Mirrors the API token DTO in `src/dto/` (backend).
export interface ApiToken {
    id: string;
    name: string;
    token_prefix: string;
    user_id: string;
    user_name?: string | null;
    user_email?: string | null;
    created_at: string;
    expires_at?: string | null;
    revoked_at?: string | null;
    last_used_at?: string | null;
    is_revoked: boolean;
    is_expired: boolean;
}
