import type { Project } from './project';
import type { Role } from './role';

// Mirrors the workspace user DTOs in `src/dto/` (backend).
export interface WorkspaceUser {
    id: string;
    email: string;
    name: string;
    phone?: string;
    color: string;
    role_id: string;
    role_name: string;
    is_active: boolean;
    joined_at: string;
    project_ids: string[];
}

export interface WorkspaceUserListDto {
    users: WorkspaceUser[];
}

export interface WorkspaceUserAbilities {
    create: boolean;
    update: boolean;
}

export interface UsersIndexProps {
    users: WorkspaceUser[];
    roles: Role[];
    projects: Project[];
    abilities: WorkspaceUserAbilities;
    [key: string]: unknown;
}
