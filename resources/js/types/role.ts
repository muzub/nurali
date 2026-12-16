// Mirrors the role DTOs in `src/dto/` (backend).
export interface PermissionDto {
    id: string;
    label: string;
}

export interface Role {
    id: string;
    workspace_id?: string | null;
    name: string;
    description: string;
    is_builtin: boolean;
    permissions: string[];
}

export interface RoleListDto {
    roles: Role[];
    permission_catalog: PermissionDto[];
}

export interface RoleAbilities {
    manage: boolean;
}

export interface RolesIndexProps {
    roles: Role[];
    permission_catalog: PermissionDto[];
    abilities: RoleAbilities;
    [key: string]: unknown;
}
