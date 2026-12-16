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

// Shared Inertia props from `HandleInertiaRequests::share`.
export interface SharedPageProps {
    name: string;
    status?: string | null;
    auth: {
        user: AuthUser | null;
    };
    [key: string]: unknown;
}
