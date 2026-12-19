import type { AuthUser } from '../types/auth';

const SUPER_ADMIN_ROLE = 'super_admin';

export function hasPermission(user: AuthUser | null, permission: string): boolean {
    if (!user) {
        return false;
    }

    if (user.role_id === SUPER_ADMIN_ROLE) {
        return true;
    }

    const target = permission.toLowerCase();

    return user.permissions.some((item) => item.toLowerCase() === target);
}

// Mirrors the backend asset delete rule: `deleteOthers` OR (owner AND `deleteOwn`).
export function canDeleteAsset(user: AuthUser | null, ownerId: string | null | undefined): boolean {
    if (!user) {
        return false;
    }

    if (hasPermission(user, 'deleteOthers')) {
        return true;
    }

    return hasPermission(user, 'deleteOwn') && typeof ownerId === 'string' && ownerId === user.id;
}
