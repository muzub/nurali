import type { Project } from './project';
import type { Role } from './role';

// Mirrors the invitation DTOs in `src/dto/` (backend).
export interface Invitation {
    id: string;
    workspace_id: string;
    workspace_name: string;
    email: string;
    role_id: string;
    role_name: string;
    project_ids: string[];
    invited_by?: string | null;
    invited_by_name: string;
    expires_at: string;
    accepted_at?: string | null;
    created_at: string;
}

export interface InvitationAbilities {
    create: boolean;
}

export interface InvitationsIndexProps {
    invitations: Invitation[];
    roles: Role[];
    projects: Project[];
    abilities: InvitationAbilities;
    [key: string]: unknown;
}

export interface PublicInvitation {
    existing_account: boolean;
    valid: boolean;
    email: string;
    workspace_name: string;
    role_name: string;
    expires_at: string;
}

export interface AcceptInvitationResult {
    accepted: boolean;
    user_id: string;
    workspace_id: string;
    email: string;
    name: string;
    role_id: string;
    workspace_name: string;
}
