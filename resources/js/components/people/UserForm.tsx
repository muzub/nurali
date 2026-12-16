import { useEffect, useState, type FormEvent } from 'react';

import {
    DEFAULT_USER_COLOR,
    USER_COLOR_PRESETS,
    hasErrors,
    validateWorkspaceUserForm,
    type WorkspaceUserFormErrors,
    type WorkspaceUserFormMode,
    type WorkspaceUserFormValues,
} from '../../schemas/workspaceUser';
import type { Project, Role } from '../../types';
import Button from '../ui/Button';
import { FieldShell, TextField } from '../ui/Field';

const selectClasses =
    'h-10 w-full rounded-lg border border-line bg-white px-3 text-sm text-ink transition-colors focus:border-focus focus:outline-2 focus:outline-offset-0 focus:outline-focus/40 disabled:bg-canvas';

interface UserFormProps {
    idPrefix: string;
    mode: WorkspaceUserFormMode;
    values: WorkspaceUserFormValues;
    onChange: (patch: Partial<WorkspaceUserFormValues>) => void;
    roles: Role[];
    projects: Project[];
    onSubmit: () => void;
    processing: boolean;
    serverErrors?: WorkspaceUserFormErrors;
    submitLabel: string;
    submittingLabel: string;
    onCancel?: () => void;
}

export default function UserForm({
    idPrefix,
    mode,
    values,
    onChange,
    roles,
    projects,
    onSubmit,
    processing,
    serverErrors = {},
    submitLabel,
    submittingLabel,
    onCancel,
}: UserFormProps) {
    const [clientErrors, setClientErrors] = useState<WorkspaceUserFormErrors>({});

    useEffect(() => {
        setClientErrors({});
    }, [
        values.name,
        values.email,
        values.phone,
        values.color,
        values.role_id,
        values.password,
        values.is_active,
        values.project_ids,
    ]);

    const errors: WorkspaceUserFormErrors = { ...clientErrors, ...serverErrors };
    const selectedProjects = new Set(values.project_ids);

    function handleSubmit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();

        const nextErrors = validateWorkspaceUserForm(values, mode);
        setClientErrors(nextErrors);

        if (hasErrors(nextErrors)) {
            return;
        }

        onSubmit();
    }

    function toggleProject(projectId: string) {
        const next = new Set(values.project_ids);

        if (next.has(projectId)) {
            next.delete(projectId);
        } else {
            next.add(projectId);
        }

        onChange({ project_ids: [...next] });
    }

    const passwordField = (
        <TextField
            id={`${idPrefix}-password`}
            label={mode === 'create' ? 'Password' : 'Password baru'}
            type="password"
            placeholder="••••••••"
            value={values.password}
            onChange={(event) => onChange({ password: event.target.value })}
            error={errors.password}
            hint={
                mode === 'create'
                    ? 'Opsional, minimal 8 karakter. Kosongkan agar password diatur kemudian.'
                    : 'Kosongkan jika tidak diubah. Minimal 8 karakter jika diisi.'
            }
            autoComplete="new-password"
        />
    );

    return (
        <form onSubmit={handleSubmit} noValidate className="flex flex-col gap-4">
            <TextField
                id={`${idPrefix}-name`}
                label="Nama"
                placeholder="Nama lengkap"
                value={values.name}
                onChange={(event) => onChange({ name: event.target.value })}
                error={errors.name}
                maxLength={255}
                required
                autoComplete="off"
            />

            {mode === 'create' ? (
                <TextField
                    id={`${idPrefix}-email`}
                    label="Email"
                    type="email"
                    placeholder="nama@institusi.ac.id"
                    value={values.email}
                    onChange={(event) => onChange({ email: event.target.value })}
                    error={errors.email}
                    maxLength={255}
                    required
                    autoComplete="off"
                />
            ) : null}

            <TextField
                id={`${idPrefix}-phone`}
                label="Telepon"
                type="tel"
                placeholder="08xxxxxxxxxx"
                value={values.phone}
                onChange={(event) => onChange({ phone: event.target.value })}
                error={errors.phone}
                hint="Opsional."
                maxLength={64}
                autoComplete="off"
            />

            <div className="flex flex-col gap-2">
                <span className="text-xs font-semibold tracking-wide text-ink/80 uppercase">Warna avatar</span>
                <div className="flex flex-wrap items-center gap-2">
                    <input
                        id={`${idPrefix}-color`}
                        type="color"
                        value={/^#[0-9a-fA-F]{6}$/.test(values.color) ? values.color : DEFAULT_USER_COLOR}
                        onChange={(event) => onChange({ color: event.target.value })}
                        aria-label="Pilih warna avatar"
                        className="h-9 w-11 cursor-pointer rounded-lg border border-line bg-white p-1"
                    />
                    {USER_COLOR_PRESETS.map((preset) => (
                        <button
                            key={preset}
                            type="button"
                            onClick={() => onChange({ color: preset })}
                            aria-label={`Gunakan warna ${preset}`}
                            aria-pressed={values.color.toLowerCase() === preset}
                            className={`h-7 w-7 rounded-full border-2 transition-transform hover:scale-110 ${
                                values.color.toLowerCase() === preset
                                    ? 'border-ink'
                                    : 'border-white shadow-sm ring-1 ring-line'
                            }`}
                            style={{ backgroundColor: preset }}
                        />
                    ))}
                    <span className="ml-1 font-mono text-xs text-muted">{values.color}</span>
                </div>
                {errors.color ? (
                    <p role="alert" className="text-xs text-rose-700">
                        {errors.color}
                    </p>
                ) : null}
            </div>

            <FieldShell id={`${idPrefix}-role`} label="Role" error={errors.role_id}>
                <select
                    id={`${idPrefix}-role`}
                    value={values.role_id}
                    onChange={(event) => onChange({ role_id: event.target.value })}
                    aria-invalid={errors.role_id ? true : undefined}
                    aria-describedby={errors.role_id ? `${idPrefix}-role-error` : undefined}
                    className={selectClasses}
                    required
                >
                    <option value="" disabled>
                        Pilih role
                    </option>
                    {roles.map((role) => (
                        <option key={role.id} value={role.id}>
                            {role.name} ({role.is_builtin ? 'Bawaan' : 'Kustom'})
                        </option>
                    ))}
                </select>
            </FieldShell>

            {mode === 'edit' ? (
                <label
                    htmlFor={`${idPrefix}-active`}
                    className="flex cursor-pointer items-start gap-3 rounded-xl border border-line bg-canvas/60 px-3 py-2.5"
                >
                    <input
                        id={`${idPrefix}-active`}
                        type="checkbox"
                        checked={values.is_active}
                        onChange={(event) => onChange({ is_active: event.target.checked })}
                        className="mt-0.5 h-4 w-4 shrink-0 cursor-pointer accent-primary"
                    />
                    <span className="flex flex-col">
                        <span className="text-sm font-medium text-ink">Akun aktif</span>
                        <span className="text-xs leading-relaxed text-muted">
                            {values.is_active
                                ? 'Anggota dapat masuk ke workspace.'
                                : 'Anggota tidak dapat masuk sampai diaktifkan kembali.'}
                        </span>
                    </span>
                </label>
            ) : null}

            {mode === 'create' ? passwordField : null}

            <fieldset className="flex flex-col gap-1.5">
                <legend className="text-xs font-semibold tracking-wide text-ink/80 uppercase">Proyek</legend>
                {projects.length === 0 ? (
                    <p className="rounded-lg border border-dashed border-line px-3 py-2 text-xs text-muted">
                        Belum ada proyek di workspace.
                    </p>
                ) : (
                    <div className="flex max-h-48 flex-col gap-0.5 overflow-y-auto rounded-lg border border-line bg-white p-1.5">
                        {projects.map((project) => {
                            const inputId = `${idPrefix}-project-${project.id.replace(/[^a-zA-Z0-9_-]/g, '-')}`;
                            const checked = selectedProjects.has(project.id);

                            return (
                                <label
                                    key={project.id}
                                    htmlFor={inputId}
                                    className="flex cursor-pointer items-center gap-2.5 rounded-md px-2 py-1.5 transition-colors hover:bg-canvas"
                                >
                                    <input
                                        id={inputId}
                                        type="checkbox"
                                        checked={checked}
                                        onChange={() => toggleProject(project.id)}
                                        className="h-4 w-4 shrink-0 cursor-pointer accent-primary"
                                    />
                                    <span
                                        className="h-2.5 w-2.5 shrink-0 rounded-full ring-2 ring-white"
                                        style={{ backgroundColor: project.color || '#64748b' }}
                                        aria-hidden="true"
                                    />
                                    <span className="min-w-0 text-sm leading-tight text-ink">
                                        {project.name}
                                        {project.is_archived ? <span className="text-muted"> (diarsipkan)</span> : null}
                                    </span>
                                </label>
                            );
                        })}
                    </div>
                )}
                {errors.project_ids ? (
                    <p role="alert" className="text-xs text-rose-700">
                        {errors.project_ids}
                    </p>
                ) : (
                    <p className="text-xs text-muted">Pilih proyek yang dapat diakses anggota ini.</p>
                )}
            </fieldset>

            {mode === 'edit' ? passwordField : null}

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
