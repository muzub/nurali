import { useForm } from '@inertiajs/react';
import { useState, type FormEvent } from 'react';

import Button from '../ui/Button';
import { FieldShell, TextField } from '../ui/Field';

const selectClasses =
    'h-10 w-full rounded-lg border border-line bg-white px-3 text-sm text-ink transition-colors focus:border-focus focus:outline-2 focus:outline-offset-0 focus:outline-focus/40 disabled:bg-canvas disabled:text-muted';

type ExportFormValues = {
    asset_id: string;
    format: string;
    status_filter: string;
    date_from: string;
    date_to: string;
};

type ClientErrors = {
    format?: string;
    date_from?: string;
    date_to?: string;
};

const FORMAT_OPTIONS = [
    { value: 'csv', label: 'CSV — untuk spreadsheet' },
    { value: 'xlsx', label: 'XLSX — Excel' },
    { value: 'pdf', label: 'PDF — ringkasan' },
    { value: 'zip', label: 'ZIP — arsip lampiran' },
] as const;

const STATUS_OPTIONS = [
    { value: '', label: 'Semua status' },
    { value: 'pending', label: 'pending' },
    { value: 'approved', label: 'approved' },
    { value: 'rejected', label: 'rejected' },
    { value: 'in_review', label: 'in_review' },
    { value: 'received', label: 'received' },
] as const;

const FIELD_ERROR_KEYS = new Set(['asset_id', 'format', 'status_filter', 'date_from', 'date_to']);

function validateExportForm(values: ExportFormValues): ClientErrors {
    const errors: ClientErrors = {};

    if (!FORMAT_OPTIONS.some((option) => option.value === values.format)) {
        errors.format = 'Pilih format export yang tersedia.';
    }

    const fromRaw = values.date_from.trim();
    const toRaw = values.date_to.trim();
    const fromDate = fromRaw === '' ? null : new Date(fromRaw);
    const toDate = toRaw === '' ? null : new Date(toRaw);
    const fromValid = fromDate !== null && !Number.isNaN(fromDate.getTime());
    const toValid = toDate !== null && !Number.isNaN(toDate.getTime());

    if (fromDate !== null && !fromValid) {
        errors.date_from = 'Tanggal dari tidak valid. Gunakan format RFC3339/ISO UTC, mis. 2026-01-01T00:00:00Z.';
    }

    if (toDate !== null && !toValid) {
        errors.date_to = 'Tanggal sampai tidak valid. Gunakan format RFC3339/ISO UTC, mis. 2026-01-01T00:00:00Z.';
    }

    if (
        fromDate !== null &&
        toDate !== null &&
        !Number.isNaN(fromDate.getTime()) &&
        !Number.isNaN(toDate.getTime()) &&
        toDate.getTime() < fromDate.getTime()
    ) {
        errors.date_to = 'Tanggal sampai harus sama dengan atau setelah tanggal dari.';
    }

    return errors;
}

interface ExportCreatePanelProps {
    assetId: string;
}

export default function ExportCreatePanel({ assetId }: ExportCreatePanelProps) {
    const form = useForm<ExportFormValues>({
        asset_id: assetId,
        format: 'csv',
        status_filter: '',
        date_from: '',
        date_to: '',
    });
    const [clientErrors, setClientErrors] = useState<ClientErrors>({});

    const serverErrors = form.errors as Record<string, string | undefined>;
    const generalErrorEntry = Object.entries(serverErrors).find(
        ([key, message]) => !FIELD_ERROR_KEYS.has(key) && typeof message === 'string' && message.trim() !== '',
    );
    const generalError = generalErrorEntry ? generalErrorEntry[1] : null;
    const assetError = serverErrors.asset_id;
    const formatError = clientErrors.format ?? serverErrors.format;
    const statusError = serverErrors.status_filter;
    const dateFromError = clientErrors.date_from ?? serverErrors.date_from;
    const dateToError = clientErrors.date_to ?? serverErrors.date_to;

    function clearClientError(field: keyof ClientErrors) {
        setClientErrors((previous) => {
            if (previous[field] === undefined) {
                return previous;
            }

            return { ...previous, [field]: undefined };
        });
    }

    function handleFormatChange(value: string) {
        form.setData('format', value);
        clearClientError('format');
    }

    function handleFromChange(value: string) {
        form.setData('date_from', value);
        clearClientError('date_from');
        clearClientError('date_to');
    }

    function handleToChange(value: string) {
        form.setData('date_to', value);
        clearClientError('date_to');
    }

    function handleSubmit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();

        if (form.processing) {
            return;
        }

        const nextErrors = validateExportForm(form.data);
        setClientErrors(nextErrors);

        if (Object.keys(nextErrors).some((key) => nextErrors[key as keyof ClientErrors] !== undefined)) {
            return;
        }

        form.transform((data) => {
            const payload: Record<string, string> = {
                asset_id: assetId || data.asset_id,
                format: data.format,
            };

            if (data.status_filter.trim() !== '') {
                payload.status_filter = data.status_filter.trim();
            }

            if (data.date_from.trim() !== '') {
                payload.date_from = data.date_from.trim();
            }

            if (data.date_to.trim() !== '') {
                payload.date_to = data.date_to.trim();
            }

            return payload;
        });

        form.post('/reports/exports', {
            preserveScroll: true,
            onSuccess: () => {
                setClientErrors({});
                form.reset('status_filter', 'date_from', 'date_to');
                form.clearErrors();
            },
        });
    }

    return (
        <section
            aria-label="Buat export"
            className="rounded-2xl border border-line bg-white p-5 shadow-[0_1px_2px_rgba(38,51,42,0.04)]"
        >
            <div className="mb-4">
                <h2 className="font-display text-base font-bold text-ink">Buat export</h2>
                <p className="mt-1 text-xs leading-relaxed text-muted">
                    Pilih format dan filter opsional. File export berlaku 24 jam sejak dibuat.
                </p>
            </div>

            <form onSubmit={handleSubmit} noValidate className="flex flex-col gap-4">
                {assetError ? (
                    <p
                        role="alert"
                        className="rounded-lg border border-rose-200 bg-rose-50 px-3 py-2 text-xs text-rose-800"
                    >
                        {assetError}
                    </p>
                ) : null}

                {generalError ? (
                    <p
                        role="alert"
                        className="rounded-lg border border-rose-200 bg-rose-50 px-3 py-2 text-xs text-rose-800"
                    >
                        {generalError}
                    </p>
                ) : null}

                <FieldShell
                    id="report-export-format"
                    label="Format"
                    error={formatError}
                    hint="CSV untuk spreadsheet, XLSX untuk Excel, PDF ringkasan, ZIP arsip lampiran."
                >
                    <select
                        id="report-export-format"
                        value={form.data.format}
                        onChange={(event) => handleFormatChange(event.target.value)}
                        className={selectClasses}
                        disabled={form.processing}
                    >
                        {FORMAT_OPTIONS.map((option) => (
                            <option key={option.value} value={option.value}>
                                {option.label}
                            </option>
                        ))}
                    </select>
                </FieldShell>

                {form.data.format === 'zip' ? (
                    <p
                        role="note"
                        className="rounded-lg border border-amber-200 bg-amber-50 px-3 py-2 text-xs leading-relaxed text-amber-900"
                    >
                        Saat ini belum ada lampiran file yang didukung. Export ZIP dapat gagal bila halaman tidak
                        memiliki lampiran; gunakan CSV, XLSX, atau PDF untuk data jawaban.
                    </p>
                ) : null}

                <FieldShell
                    id="report-export-status"
                    label="Filter status (opsional)"
                    error={statusError}
                    hint="Kosongkan untuk menyertakan semua status respons."
                >
                    <select
                        id="report-export-status"
                        value={form.data.status_filter}
                        onChange={(event) => form.setData('status_filter', event.target.value)}
                        className={selectClasses}
                        disabled={form.processing}
                    >
                        {STATUS_OPTIONS.map((option) => (
                            <option key={option.value} value={option.value}>
                                {option.label}
                            </option>
                        ))}
                    </select>
                </FieldShell>

                <div className="grid gap-4 sm:grid-cols-2">
                    <TextField
                        id="report-export-date-from"
                        label="Dari tanggal (UTC)"
                        placeholder="2026-01-01T00:00:00Z"
                        value={form.data.date_from}
                        onChange={(event) => handleFromChange(event.target.value)}
                        error={dateFromError}
                        hint="RFC3339/ISO UTC. Kosong = tanpa batas."
                        autoComplete="off"
                        spellCheck={false}
                        disabled={form.processing}
                        className="font-mono"
                    />
                    <TextField
                        id="report-export-date-to"
                        label="Sampai tanggal (UTC)"
                        placeholder="2026-01-31T23:59:59Z"
                        value={form.data.date_to}
                        onChange={(event) => handleToChange(event.target.value)}
                        error={dateToError}
                        hint="RFC3339/ISO UTC. Kosong = tanpa batas."
                        autoComplete="off"
                        spellCheck={false}
                        disabled={form.processing}
                        className="font-mono"
                    />
                </div>

                <Button type="submit" disabled={form.processing} className="w-full">
                    {form.processing ? 'Memproses…' : 'Buat export'}
                </Button>

                <p className="rounded-lg border border-line/70 bg-canvas/50 px-3 py-2 text-[11px] leading-relaxed text-muted">
                    File export berlaku 24 jam. Unduhan tersedia di daftar export setelah status completed.
                </p>
            </form>
        </section>
    );
}
