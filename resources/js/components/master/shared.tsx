import type { Project } from '../../types';
import Button from '../ui/Button';
import { FieldShell } from '../ui/Field';

export const selectClasses =
    'h-10 w-full rounded-lg border border-line bg-white px-3 text-sm text-ink transition-colors focus:border-focus focus:outline-2 focus:outline-offset-0 focus:outline-focus/40 disabled:bg-canvas disabled:text-muted';

export const cardClasses = 'rounded-2xl border border-line bg-white p-5 shadow-[0_1px_2px_rgba(38,51,42,0.04)]';

interface ProjectSelectFieldProps {
    id: string;
    label?: string;
    value: string;
    projects: Project[];
    error?: string;
    hint?: string;
    disabled?: boolean;
    onChange: (value: string) => void;
}

export function ProjectSelectField({
    id,
    label = 'Proyek',
    value,
    projects,
    error,
    hint = 'Opsional. Kosongkan jika berlaku untuk seluruh workspace.',
    disabled = false,
    onChange,
}: ProjectSelectFieldProps) {
    return (
        <FieldShell id={id} label={label} error={error} hint={hint}>
            <select
                id={id}
                value={value}
                onChange={(event) => onChange(event.target.value)}
                aria-invalid={error ? true : undefined}
                aria-describedby={error ? `${id}-error` : undefined}
                className={selectClasses}
                disabled={disabled}
            >
                <option value="">Tanpa proyek</option>
                {projects.map((project) => (
                    <option key={project.id} value={project.id}>
                        {project.name}
                        {project.is_archived ? ' (diarsipkan)' : ''}
                    </option>
                ))}
            </select>
        </FieldShell>
    );
}

interface ErrorBannerProps {
    message?: string | null;
    conflict?: boolean;
    onReload?: () => void;
}

export function ErrorBanner({ message, conflict = false, onReload }: ErrorBannerProps) {
    if (!message) {
        return null;
    }

    return (
        <div
            role="alert"
            className="flex flex-col gap-2 rounded-xl border border-rose-200 bg-rose-50 px-3 py-2.5 text-xs text-rose-800"
        >
            <p className="leading-relaxed">{message}</p>
            {conflict && onReload ? (
                <div>
                    <Button type="button" variant="secondary" size="sm" onClick={onReload}>
                        Muat ulang halaman
                    </Button>
                </div>
            ) : null}
        </div>
    );
}
