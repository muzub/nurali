import { useEffect, useState, type FormEvent } from 'react';

import {
    applyRolePreset,
    checkRoleDependencyIssues,
    findMatchingPreset,
    getRolePreset,
    sanitizeRoleId,
    type RolePreset,
} from '../../lib/rolePresets';
import {
    hasErrors,
    orderPermissions,
    validateRoleForm,
    type RoleFormErrors,
    type RoleFormMode,
    type RoleFormValues,
} from '../../schemas/role';
import type { PermissionDto } from '../../types';
import Badge from '../ui/Badge';
import Button from '../ui/Button';
import { TextareaField, TextField } from '../ui/Field';
import RolePresetsPicker from './RolePresetsPicker';

interface RoleFormProps {
    idPrefix: string;
    mode?: RoleFormMode;
    values: RoleFormValues;
    onChange: (patch: Partial<RoleFormValues>) => void;
    permissionCatalog: PermissionDto[];
    onSubmit: () => void;
    processing: boolean;
    serverErrors?: RoleFormErrors;
    submitLabel: string;
    submittingLabel: string;
    onCancel?: () => void;
}

export default function RoleForm({
    idPrefix,
    mode = 'create',
    values,
    onChange,
    permissionCatalog,
    onSubmit,
    processing,
    serverErrors = {},
    submitLabel,
    submittingLabel,
    onCancel,
}: RoleFormProps) {
    const [clientErrors, setClientErrors] = useState<RoleFormErrors>({});
    const [appliedPresetId, setAppliedPresetId] = useState<string | null>(null);

    useEffect(() => {
        setClientErrors({});
    }, [values.id, values.name, values.description, values.permissions]);

    const errors: RoleFormErrors = { ...clientErrors, ...serverErrors };
    const selectedPermissions = new Set(values.permissions);
    const dependencyIssues = checkRoleDependencyIssues(values.permissions);
    const matchedPresetId = findMatchingPreset(values.permissions);
    const matchedPreset = matchedPresetId ? getRolePreset(matchedPresetId) : null;
    const activePresetId = mode === 'create' ? resolveActivePresetId() : null;

    function presetPermissionsMatch(presetId: string): boolean {
        const presetPermissions = applyRolePreset(presetId);

        if (presetPermissions === null) {
            return false;
        }

        const expected = new Set(presetPermissions.map((permission) => permission.toLowerCase()));
        const actual = new Set(values.permissions.map((permission) => permission.toLowerCase()));

        if (expected.size !== actual.size) {
            return false;
        }

        return [...expected].every((permission) => actual.has(permission));
    }

    function resolveActivePresetId(): string | null {
        if (appliedPresetId && presetPermissionsMatch(appliedPresetId)) {
            return appliedPresetId;
        }

        return matchedPresetId;
    }

    function handleSubmit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();

        const nextErrors = validateRoleForm(values, mode);
        setClientErrors(nextErrors);

        if (hasErrors(nextErrors)) {
            return;
        }

        onSubmit();
    }

    function togglePermission(permissionId: string) {
        const next = new Set(values.permissions);

        if (next.has(permissionId)) {
            next.delete(permissionId);
        } else {
            next.add(permissionId);
        }

        onChange({ permissions: orderPermissions([...next], permissionCatalog) });
    }

    function applyPreset(preset: RolePreset) {
        const presetPermissions = applyRolePreset(preset.id);

        if (presetPermissions === null) {
            return;
        }

        const patch: Partial<RoleFormValues> = {
            permissions: orderPermissions(presetPermissions, permissionCatalog),
        };

        if (values.id.trim() === '') {
            patch.id = sanitizeRoleId(preset.id);
        }

        if (values.name.trim() === '') {
            patch.name = preset.label;
        }

        setAppliedPresetId(preset.id);
        onChange(patch);
    }

    function addMissingDependencies() {
        if (dependencyIssues.length === 0) {
            return;
        }

        const existing = new Set(values.permissions.map((permission) => permission.toLowerCase()));
        const additions: string[] = [];

        for (const issue of dependencyIssues) {
            const key = issue.requires.toLowerCase();

            if (existing.has(key)) {
                continue;
            }

            existing.add(key);
            const catalogEntry = permissionCatalog.find((permission) => permission.id.toLowerCase() === key);
            additions.push(catalogEntry ? catalogEntry.id : issue.requires);
        }

        if (additions.length === 0) {
            return;
        }

        onChange({ permissions: orderPermissions([...values.permissions, ...additions], permissionCatalog) });
    }

    return (
        <form onSubmit={handleSubmit} noValidate className="flex flex-col gap-4">
            {mode === 'create' ? <RolePresetsPicker activePresetId={activePresetId} onSelect={applyPreset} /> : null}

            <TextField
                id={`${idPrefix}-id`}
                label="ID role"
                placeholder="contoh: content_editor"
                value={values.id}
                onChange={(event) => onChange({ id: event.target.value })}
                error={errors.id}
                hint={
                    mode === 'edit'
                        ? 'ID role tidak dapat diubah.'
                        : 'Gunakan huruf kecil, angka, - dan _ tanpa spasi. Contoh: content_editor.'
                }
                maxLength={64}
                required={mode === 'create'}
                disabled={mode === 'edit'}
                autoComplete="off"
                spellCheck={false}
                className="font-mono"
            />

            <TextField
                id={`${idPrefix}-name`}
                label="Nama role"
                placeholder="Contoh: Content Editor"
                value={values.name}
                onChange={(event) => onChange({ name: event.target.value })}
                error={errors.name}
                maxLength={100}
                required
                autoComplete="off"
            />

            <TextareaField
                id={`${idPrefix}-description`}
                label="Deskripsi"
                placeholder="Tugas dan cakupan akses role ini…"
                value={values.description}
                onChange={(event) => onChange({ description: event.target.value })}
                error={errors.description}
                maxLength={1000}
            />

            <fieldset className="flex flex-col gap-2">
                <legend className="text-xs font-semibold tracking-wide text-ink/80 uppercase">
                    Izin ({values.permissions.length} dipilih)
                </legend>
                {matchedPreset ? (
                    <div>
                        <Badge tone="info">Cocok dengan preset: {matchedPreset.label}</Badge>
                    </div>
                ) : null}
                {permissionCatalog.length === 0 ? (
                    <p className="rounded-lg border border-dashed border-line px-3 py-2 text-xs text-muted">
                        Katalog izin belum tersedia.
                    </p>
                ) : (
                    <div className="flex max-h-64 flex-col gap-0.5 overflow-y-auto rounded-lg border border-line bg-white p-1.5">
                        {permissionCatalog.map((permission) => {
                            const inputId = `${idPrefix}-permission-${permission.id.replace(/[^a-zA-Z0-9_-]/g, '-')}`;
                            const checked = selectedPermissions.has(permission.id);

                            return (
                                <label
                                    key={permission.id}
                                    htmlFor={inputId}
                                    className="flex cursor-pointer items-start gap-2.5 rounded-md px-2 py-1.5 transition-colors hover:bg-canvas"
                                >
                                    <input
                                        id={inputId}
                                        type="checkbox"
                                        checked={checked}
                                        onChange={() => togglePermission(permission.id)}
                                        className="mt-0.5 h-4 w-4 shrink-0 cursor-pointer accent-primary"
                                    />
                                    <span className="flex min-w-0 flex-col">
                                        <span className="text-sm leading-tight font-medium text-ink">
                                            {permission.label}
                                        </span>
                                        <span className="font-mono text-[11px] text-muted">{permission.id}</span>
                                    </span>
                                </label>
                            );
                        })}
                    </div>
                )}
                {errors.permissions ? (
                    <p role="alert" className="text-xs text-rose-700">
                        {errors.permissions}
                    </p>
                ) : (
                    <p className="text-xs text-muted">Centang izin yang dimiliki role ini.</p>
                )}
            </fieldset>

            {dependencyIssues.length > 0 ? (
                <div
                    role="status"
                    className="flex flex-col gap-2 rounded-xl border border-amber-200 bg-amber-50 px-3 py-2.5 text-xs text-amber-900"
                >
                    <div className="flex flex-col gap-1">
                        <p className="font-semibold">Peringatan ketergantungan izin</p>
                        <ul className="list-disc space-y-0.5 pl-4">
                            {dependencyIssues.map((issue) => (
                                <li key={`${issue.permission}-${issue.requires}`}>{issue.message}</li>
                            ))}
                        </ul>
                    </div>
                    <div className="flex flex-wrap items-center gap-2">
                        <Button type="button" variant="secondary" size="sm" onClick={addMissingDependencies}>
                            Tambahkan izin yang kurang
                        </Button>
                        <span className="text-[11px] text-amber-800/80">
                            Tidak menghalangi penyimpanan; server tetap memvalidasi.
                        </span>
                    </div>
                </div>
            ) : null}

            <div className="flex items-center gap-2 pt-1">
                <Button type="submit" disabled={processing}>
                    {processing ? submittingLabel : submitLabel}
                </Button>
                {onCancel ? (
                    <Button type="button" variant="ghost" onClick={onCancel} disabled={processing}>
                        Batal
                    </Button>
                ) : null}
            </div>
        </form>
    );
}
