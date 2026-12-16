import { useEffect, useState, type FormEvent } from 'react';

import {
    hasErrors,
    validateInvitationForm,
    type InvitationFormErrors,
    type InvitationFormValues,
} from '../../schemas/invitations';
import type { Project, Role } from '../../types';
import Badge from '../ui/Badge';
import Button from '../ui/Button';
import { FieldShell, TextField } from '../ui/Field';

const selectClasses =
    'h-10 w-full rounded-lg border border-line bg-white px-3 text-sm text-ink transition-colors focus:border-focus focus:outline-2 focus:outline-offset-0 focus:outline-focus/40 disabled:bg-canvas';

interface InvitationFormProps {
    idPrefix: string;
    values: InvitationFormValues;
    onChange: (patch: Partial<InvitationFormValues>) => void;
    roles: Role[];
    projects: Project[];
    onSubmit: () => void;
    processing: boolean;
    serverErrors?: InvitationFormErrors;
}

export default function InvitationForm({
    idPrefix,
    values,
    onChange,
    roles,
    projects,
    onSubmit,
    processing,
    serverErrors = {},
}: InvitationFormProps) {
    const [clientErrors, setClientErrors] = useState<InvitationFormErrors>({});

    useEffect(() => {
        setClientErrors({});
    }, [values.email, values.role_id, values.project_ids]);

    const errors: InvitationFormErrors = { ...clientErrors, ...serverErrors };
    const selectedProjects = new Set(values.project_ids);
    const selectedRole = roles.find((role) => role.id === values.role_id) ?? null;

    function handleSubmit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();

        const nextErrors = validateInvitationForm(values);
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

    return (
        <form onSubmit={handleSubmit} noValidate className="flex flex-col gap-4">
            {errors.general ? (
                <p
                    role="alert"
                    className="rounded-lg border border-rose-200 bg-rose-50 px-3 py-2 text-xs leading-relaxed text-rose-800"
                >
                    {errors.general}
                </p>
            ) : null}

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
                {selectedRole ? (
                    <div className="mt-1.5 flex flex-wrap items-center gap-1.5 text-xs text-muted">
                        <Badge tone={selectedRole.is_builtin ? 'info' : 'neutral'}>
                            {selectedRole.is_builtin ? 'Bawaan' : 'Kustom'}
                        </Badge>
                        <span className="font-mono text-[11px]">{selectedRole.id}</span>
                        {selectedRole.description ? (
                            <span className="w-full leading-relaxed">{selectedRole.description}</span>
                        ) : null}
                    </div>
                ) : null}
            </FieldShell>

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
                    <p className="text-xs text-muted">
                        Opsional. Pilih proyek yang dapat diakses staf ini setelah bergabung.
                    </p>
                )}
            </fieldset>

            <div className="flex items-center gap-2 pt-1">
                <Button type="submit" disabled={processing}>
                    {processing ? 'Mengirim…' : 'Kirim undangan'}
                </Button>
            </div>
        </form>
    );
}
