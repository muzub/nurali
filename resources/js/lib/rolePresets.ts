export type RolePresetCategory = 'Akademik' | 'Operasional' | 'Review' | 'Audit' | 'Event' | 'Kepatuhan';

export type RolePreset = {
    id: string;
    label: string;
    description: string;
    category: RolePresetCategory;
    permissions: string[];
};

export type PermissionDependency = {
    permission: string;
    requires: string;
};

export type RoleDependencyIssue = {
    permission: string;
    requires: string;
    message: string;
};

const PERMISSION_LABELS: Record<string, string> = {
    create: 'Create',
    edit: 'Edit',
    publish: 'Publish',
    deleteOwn: 'Delete own',
    deleteOthers: 'Delete others',
    responses: 'Responses',
    export: 'Export',
    approve: 'Approve',
    master: 'Master data',
    users: 'Users',
    settings: 'Settings',
    features: 'Features',
    sensitive: 'Sensitive data',
    checkin: 'Check-in',
};

function permissionLabel(permission: string): string {
    const key = permission.toLowerCase();
    const match = Object.entries(PERMISSION_LABELS).find(([id]) => id.toLowerCase() === key);
    return match ? match[1] : permission;
}

function toPermissionSet(permissions: string[]): Set<string> {
    return new Set(
        permissions.map((permission) => permission.trim().toLowerCase()).filter((permission) => permission.length > 0),
    );
}

function permissionSignature(permissions: string[]): string {
    return [...toPermissionSet(permissions)].sort().join('|');
}

// Template izin untuk role kustom baru. Preset tidak membuat role bawaan baru di backend.
export const ROLE_PRESETS: RolePreset[] = [
    {
        id: 'instructor',
        label: 'Instruktur',
        description:
            'Mengelola formulir kelas, mempublikasikannya, serta melihat dan mengekspor respons untuk kegiatan pengajaran.',
        category: 'Akademik',
        permissions: ['create', 'edit', 'publish', 'deleteOwn', 'responses', 'export'],
    },
    {
        id: 'academic_ops',
        label: 'Operasional Akademik',
        description:
            'Mengelola formulir akademik, data referensi, menyetujui pengajuan, serta menangani data sensitif dan ekspor.',
        category: 'Akademik',
        permissions: [
            'create',
            'edit',
            'publish',
            'deleteOwn',
            'responses',
            'export',
            'approve',
            'master',
            'sensitive',
        ],
    },
    {
        id: 'hr_ops',
        label: 'Operasional SDM',
        description:
            'Mengelola formulir kepegawaian, data referensi, menyetujui pengajuan, serta menangani data sensitif dan ekspor.',
        category: 'Operasional',
        permissions: [
            'create',
            'edit',
            'publish',
            'deleteOwn',
            'responses',
            'export',
            'approve',
            'master',
            'sensitive',
        ],
    },
    {
        id: 'reviewer',
        label: 'Peninjau',
        description: 'Memeriksa dan menyetujui pengajuan yang masuk tanpa mengubah konten formulir.',
        category: 'Review',
        permissions: ['responses', 'approve'],
    },
    {
        id: 'event_coord',
        label: 'Koordinator Acara',
        description: 'Mengelola formulir acara, mengekspor data peserta, menyetujui pengajuan, dan menangani check-in.',
        category: 'Event',
        permissions: ['create', 'edit', 'publish', 'deleteOwn', 'responses', 'export', 'approve', 'checkin'],
    },
    {
        id: 'gatekeeper',
        label: 'Petugas Gerbang',
        description: 'Hanya melakukan check-in peserta di lokasi kegiatan.',
        category: 'Event',
        permissions: ['checkin'],
    },
    {
        id: 'ticket_auditor',
        label: 'Auditor Tiket',
        description: 'Melihat dan mengekspor data tiket layanan, termasuk akses ke data sensitif.',
        category: 'Audit',
        permissions: ['responses', 'export', 'sensitive'],
    },
    {
        id: 'brand_lead',
        label: 'Koordinator Brand',
        description: 'Mengelola konten formulir dan kampanye brand serta melihat respons yang masuk.',
        category: 'Operasional',
        permissions: ['create', 'edit', 'publish', 'deleteOwn', 'responses'],
    },
    {
        id: 'compliance',
        label: 'Kepatuhan',
        description: 'Melihat dan mengekspor data respons untuk kebutuhan pemeriksaan kepatuhan.',
        category: 'Kepatuhan',
        permissions: ['responses', 'export'],
    },
];

export const PERMISSION_DEPENDENCIES: PermissionDependency[] = [
    { permission: 'publish', requires: 'edit' },
    { permission: 'deleteOthers', requires: 'deleteOwn' },
    { permission: 'export', requires: 'responses' },
    { permission: 'approve', requires: 'responses' },
    { permission: 'sensitive', requires: 'responses' },
];

export function getRolePreset(presetId: string): RolePreset | null {
    const target = presetId.trim().toLowerCase();

    if (!target) {
        return null;
    }

    return ROLE_PRESETS.find((preset) => preset.id.toLowerCase() === target) ?? null;
}

export function applyRolePreset(presetId: string): string[] | null {
    const preset = getRolePreset(presetId);
    return preset ? [...preset.permissions] : null;
}

export function checkRoleDependencyIssues(permissions: string[]): RoleDependencyIssue[] {
    const granted = toPermissionSet(permissions);
    const issues: RoleDependencyIssue[] = [];

    for (const dependency of PERMISSION_DEPENDENCIES) {
        if (granted.has(dependency.permission.toLowerCase()) && !granted.has(dependency.requires.toLowerCase())) {
            issues.push({
                permission: dependency.permission,
                requires: dependency.requires,
                message: `Izin ${permissionLabel(dependency.permission)} membutuhkan izin ${permissionLabel(dependency.requires)}.`,
            });
        }
    }

    return issues;
}

export function findMatchingPreset(permissions: string[]): string | null {
    const signature = permissionSignature(permissions);

    if (!signature) {
        return null;
    }

    const match = ROLE_PRESETS.find((preset) => permissionSignature(preset.permissions) === signature);
    return match ? match.id : null;
}

export function sanitizeRoleId(input: string): string {
    return input
        .trim()
        .toLowerCase()
        .replace(/[^a-z0-9_-]+/g, '-')
        .replace(/^-+|-+$/g, '')
        .slice(0, 64)
        .replace(/-+$/g, '');
}
