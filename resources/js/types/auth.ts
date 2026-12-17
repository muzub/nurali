// Mirrors `app::dto::auth::AuthUserDto` in src/dto/auth.rs.
export interface AuthUser {
    id: string;
    email: string;
    name: string;
    workspace_id: string;
    workspace_name: string;
    role_id: string;
    permissions: string[];
}

export interface GoogleAuthShared {
    configured: boolean;
    enabled: boolean;
    allowed_domain: string;
}

// Shared Inertia props from `HandleInertiaRequests::share`.
export interface SharedPageProps {
    name: string;
    status?: string | null;
    auth: {
        user: AuthUser | null;
    };
    google_auth?: GoogleAuthShared;
    google_auth_error?: string | null;
    [key: string]: unknown;
}
