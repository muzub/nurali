import { router } from '@inertiajs/react';
import { useRef, useState, type ChangeEvent, type FormEvent } from 'react';

import { buildGovernanceCommitRows, governanceErrorMessage, type GovernanceDelimiter } from '../../lib/governanceCsv';
import type { GovernanceRowError, GovernanceStagingReport, Project } from '../../types';
import Badge from '../ui/Badge';
import Button, { buttonClasses } from '../ui/Button';
import { FieldShell } from '../ui/Field';

type ImportEntity = 'masters' | 'users';

interface StagingImportPanelProps {
    projects: Project[];
}

const MAX_CSV_BYTES = 15 * 1024 * 1024;
const MAX_VISIBLE_ERRORS = 100;

function readXsrfToken(): string | null {
    if (typeof document === 'undefined') {
        return null;
    }
    const entry = document.cookie
        .split(';')
        .map((part) => part.trim())
        .find((part) => part.startsWith('XSRF-TOKEN='));
    if (!entry) {
        return null;
    }
    try {
        return decodeURIComponent(entry.slice('XSRF-TOKEN='.length));
    } catch {
        return entry.slice('XSRF-TOKEN='.length);
    }
}

async function readJsonBody(response: Response): Promise<unknown> {
    try {
        return (await response.json()) as unknown;
    } catch {
        return null;
    }
}

function isRecord(value: unknown): value is Record<string, unknown> {
    return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function parseStagingReport(body: unknown): GovernanceStagingReport | null {
    if (!isRecord(body)) {
        return null;
    }
    if (
        typeof body.entity !== 'string' ||
        typeof body.total_rows !== 'number' ||
        typeof body.valid_rows !== 'number' ||
        typeof body.invalid_rows !== 'number' ||
        !Array.isArray(body.headers) ||
        !Array.isArray(body.errors) ||
        !Array.isArray(body.preview_data)
    ) {
        return null;
    }
    const headers = body.headers.filter((header): header is string => typeof header === 'string');
    const errors: GovernanceRowError[] = body.errors.filter(isRecord).map((error) => ({
        row: typeof error.row === 'number' ? error.row : 0,
        column: typeof error.column === 'string' ? error.column : '',
        value: typeof error.value === 'string' ? error.value : '',
        message: typeof error.message === 'string' ? error.message : '',
    }));
    const previewData = body.preview_data.filter(isRecord).map((row) => {
        const mapped: Record<string, string> = {};
        headers.forEach((header) => {
            const cell = row[header];
            mapped[header] = typeof cell === 'string' ? cell : '';
        });
        return mapped;
    });
    return {
        entity: body.entity,
        total_rows: body.total_rows,
        valid_rows: body.valid_rows,
        invalid_rows: body.invalid_rows,
        warnings: typeof body.warnings === 'number' ? body.warnings : 0,
        headers,
        errors,
        preview_data: previewData,
    };
}

function delimiterLabel(rawCsv: string): string {
    if (rawCsv.trim() === '') {
        return 'Otomatis';
    }
    const firstLine = rawCsv.replace(/^\uFEFF/, '').split(/\r?\n/, 1)[0] ?? '';
    let inQuotes = false;
    let tabs = 0;
    let commas = 0;
    let semicolons = 0;
    for (let index = 0; index < firstLine.length; index += 1) {
        const current = firstLine[index];
        if (inQuotes) {
            if (current === '"') {
                if (firstLine[index + 1] === '"') {
                    index += 1;
                } else {
                    inQuotes = false;
                }
            }
            continue;
        }
        if (current === '"') {
            inQuotes = true;
        } else if (current === '\t') {
            tabs += 1;
        } else if (current === ',') {
            commas += 1;
        } else if (current === ';') {
            semicolons += 1;
        }
    }
    let delimiter: GovernanceDelimiter = ',';
    if (tabs > commas && tabs > semicolons) {
        delimiter = '\t';
    } else if (semicolons > commas) {
        delimiter = ';';
    }
    return delimiter === '\t' ? 'Tab' : delimiter === ';' ? 'Titik koma (;)' : 'Koma (,)';
}

function firstError(errors: Record<string, string>, fallback: string): string {
    const message = Object.values(errors).find((value) => typeof value === 'string' && value.trim() !== '');
    return message ?? fallback;
}

export default function StagingImportPanel({ projects }: StagingImportPanelProps) {
    const [entity, setEntity] = useState<ImportEntity>('masters');
    const [rawCsv, setRawCsv] = useState('');
    const [fileName, setFileName] = useState('');
    const [projectId, setProjectId] = useState(() => projects[0]?.id ?? '');
    const [title, setTitle] = useState('');
    const [keyColumn, setKeyColumn] = useState('');
    const [report, setReport] = useState<GovernanceStagingReport | null>(null);
    const [previewedSignature, setPreviewedSignature] = useState('');
    const [previewing, setPreviewing] = useState(false);
    const [committing, setCommitting] = useState(false);
    const [importError, setImportError] = useState<string | null>(null);

    const signature = JSON.stringify([entity, rawCsv, projectId, title, keyColumn]);
    const latestSignatureRef = useRef(signature);
    latestSignatureRef.current = signature;
    const previewSequenceRef = useRef(0);

    const delimiter = delimiterLabel(rawCsv);
    const isStale = report !== null && previewedSignature !== signature;
    const mastersTargetMissing = entity === 'masters' && (projectId.trim() === '' || title.trim() === '');
    const canCommit =
        report !== null &&
        !isStale &&
        !previewing &&
        !committing &&
        report.invalid_rows === 0 &&
        report.total_rows > 0 &&
        report.preview_data.length > 0 &&
        report.headers.length > 0 &&
        !mastersTargetMissing;

    function resetPreview() {
        previewSequenceRef.current += 1;
        setReport(null);
        setPreviewedSignature('');
        setPreviewing(false);
        setImportError(null);
    }

    function handleEntityChange(next: ImportEntity) {
        setEntity(next);
        resetPreview();
    }

    function handleCsvTextChange(value: string) {
        setRawCsv(value);
        setFileName('');
        resetPreview();
    }

    async function handleFileChange(event: ChangeEvent<HTMLInputElement>) {
        const file = event.target.files?.[0];
        event.target.value = '';
        if (!file) {
            return;
        }
        if (file.size > MAX_CSV_BYTES) {
            setImportError('Ukuran file melebihi batas 15 MiB.');
            return;
        }
        try {
            const text = await file.text();
            setRawCsv(text);
            setFileName(file.name);
            resetPreview();
        } catch {
            setImportError('File CSV tidak dapat dibaca.');
        }
    }

    async function handlePreview(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        if (previewing) {
            return;
        }
        if (rawCsv.trim() === '') {
            setImportError('Tempel CSV atau unggah file terlebih dahulu.');
            return;
        }
        const submittedSignature = signature;
        const sequence = previewSequenceRef.current + 1;
        previewSequenceRef.current = sequence;
        setPreviewing(true);
        setImportError(null);
        try {
            const headers: Record<string, string> = {
                Accept: 'application/json',
                'Content-Type': 'application/json',
            };
            const xsrf = readXsrfToken();
            if (xsrf) {
                headers['X-XSRF-TOKEN'] = xsrf;
            }
            const response = await fetch('/governance/staging/preview', {
                method: 'POST',
                credentials: 'same-origin',
                headers,
                body: JSON.stringify({ entity, raw_csv: rawCsv }),
            });
            const body = await readJsonBody(response);
            if (previewSequenceRef.current !== sequence || latestSignatureRef.current !== submittedSignature) {
                return;
            }
            if (!response.ok) {
                setReport(null);
                setPreviewedSignature('');
                setImportError(governanceErrorMessage(body, 'Pratinjau gagal diproses.'));
                return;
            }
            const parsed = parseStagingReport(body);
            if (!parsed) {
                setImportError('Respons pratinjau dari server tidak valid.');
                return;
            }
            setReport(parsed);
            setPreviewedSignature(submittedSignature);
        } catch {
            if (previewSequenceRef.current === sequence) {
                setImportError('Tidak dapat terhubung ke server untuk pratinjau.');
            }
        } finally {
            if (previewSequenceRef.current === sequence) {
                setPreviewing(false);
            }
        }
    }

    function handleCommit() {
        if (!report || !canCommit) {
            return;
        }
        setImportError(null);
        let parsed: ReturnType<typeof buildGovernanceCommitRows>;
        try {
            parsed = buildGovernanceCommitRows(rawCsv);
        } catch (error) {
            setImportError(error instanceof Error ? error.message : 'CSV tidak dapat diparse.');
            return;
        }
        if (parsed.rows.length === 0) {
            setImportError('CSV tidak memiliki baris data untuk diimpor.');
            return;
        }
        if (parsed.rows.length > 5000) {
            setImportError('Jumlah baris melebihi batas 5.000 baris.');
            return;
        }
        type CommitPayload = {
            entity: ImportEntity;
            rows: Record<string, string>[];
            project_id?: string;
            title?: string;
            columns?: string[];
            key_column?: string;
        };
        const payload: CommitPayload = {
            entity,
            rows: parsed.rows,
        };
        if (entity === 'masters') {
            payload.project_id = projectId;
            payload.title = title.trim();
            payload.columns = parsed.headers;
            if (keyColumn.trim() !== '') {
                payload.key_column = keyColumn.trim();
            }
        }
        setCommitting(true);
        router.post('/governance/staging/commit', payload, {
            preserveScroll: true,
            onSuccess: () => {
                setReport(null);
                setPreviewedSignature('');
                setRawCsv('');
                setFileName('');
                setTitle('');
                setKeyColumn('');
                setImportError(null);
            },
            onError: (errors) =>
                setImportError(firstError(errors, 'Impor gagal diproses. Periksa data lalu coba lagi.')),
            onFinish: () => setCommitting(false),
        });
    }

    const visibleErrors = report ? report.errors.slice(0, MAX_VISIBLE_ERRORS) : [];
    const visibleRows = report ? report.preview_data.slice(0, 100) : [];

    return (
        <section aria-labelledby="governance-import-heading" className="card-surface flex flex-col gap-5 p-5 sm:p-6">
            <div className="flex flex-col gap-2 sm:flex-row sm:items-start sm:justify-between">
                <div className="min-w-0">
                    <h2 id="governance-import-heading" className="font-display text-lg text-ink">
                        Impor Massal (Staging)
                    </h2>
                    <p className="mt-1 text-sm leading-relaxed text-muted">
                        Unduh contoh CSV, tempel atau unggah data, jalankan pratinjau, perbaiki baris yang bermasalah,
                        lalu impor sekaligus. Pemisah koma, titik koma, atau tab terdeteksi otomatis dari baris header.
                    </p>
                </div>
                <div className="flex flex-wrap gap-1.5">
                    <a href="/governance/samples/users" className={buttonClasses('ghost', 'sm')} download>
                        Contoh CSV Pengguna
                    </a>
                    <a href="/governance/samples/masters" className={buttonClasses('ghost', 'sm')} download>
                        Contoh CSV Master
                    </a>
                </div>
            </div>

            <form onSubmit={handlePreview} className="flex flex-col gap-4" noValidate>
                <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
                    <FieldShell id="governance-import-entity" label="Jenis data">
                        <select
                            id="governance-import-entity"
                            value={entity}
                            onChange={(event) =>
                                handleEntityChange(event.target.value === 'users' ? 'users' : 'masters')
                            }
                            className="select-field h-11"
                            disabled={previewing || committing}
                        >
                            <option value="masters">Master data (dataset baru)</option>
                            <option value="users">Pengguna workspace</option>
                        </select>
                    </FieldShell>
                    <FieldShell id="governance-import-file" label="Unggah file CSV" hint="Maksimal 15 MiB.">
                        <input
                            id="governance-import-file"
                            type="file"
                            accept=".csv,.tsv,.txt,text/csv,text/tab-separated-values,text/plain"
                            onChange={handleFileChange}
                            disabled={previewing || committing}
                            className="input-field block w-full cursor-pointer py-1.5 text-sm text-muted file:mr-3 file:cursor-pointer file:rounded-[var(--r-sm)] file:border-0 file:bg-[var(--surface-2)] file:px-4 file:py-2 file:text-sm file:font-medium file:text-ink hover:file:bg-[var(--border)] disabled:cursor-not-allowed disabled:opacity-60"
                        />
                    </FieldShell>
                    <div className="surface-inset flex flex-col justify-center gap-0.5 px-4 py-2.5">
                        <span className="text-xs text-muted">Pemisah terdeteksi</span>
                        <span className="text-sm font-medium text-ink">{delimiter}</span>
                    </div>
                    <div className="surface-inset flex flex-col justify-center gap-0.5 px-4 py-2.5">
                        <span className="text-xs text-muted">Berkas dipilih</span>
                        <span className="truncate font-mono text-sm text-ink" title={fileName}>
                            {fileName || 'Belum ada file'}
                        </span>
                    </div>
                </div>

                {entity === 'masters' ? (
                    <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
                        <FieldShell id="governance-import-project" label="Proyek tujuan">
                            <select
                                id="governance-import-project"
                                value={projectId}
                                onChange={(event) => setProjectId(event.target.value)}
                                className="select-field h-11"
                                disabled={previewing || committing}
                            >
                                <option value="">Pilih proyek aktif…</option>
                                {projects.map((project) => (
                                    <option key={project.id} value={project.id}>
                                        {project.name}
                                    </option>
                                ))}
                            </select>
                        </FieldShell>
                        <FieldShell id="governance-import-title" label="Judul dataset">
                            <input
                                id="governance-import-title"
                                type="text"
                                value={title}
                                onChange={(event) => setTitle(event.target.value)}
                                placeholder="Contoh: Katalog Beasiswa 2026"
                                className="input-field h-11"
                                disabled={previewing || committing}
                            />
                        </FieldShell>
                        <FieldShell
                            id="governance-import-key"
                            label="Kolom kunci (opsional)"
                            hint="Kosongkan untuk memakai kolom pertama."
                        >
                            <input
                                id="governance-import-key"
                                type="text"
                                value={keyColumn}
                                onChange={(event) => setKeyColumn(event.target.value)}
                                placeholder="nama_kolom"
                                className="input-field h-11 font-mono"
                                disabled={previewing || committing}
                            />
                        </FieldShell>
                    </div>
                ) : (
                    <div className="alert alert-info">
                        Impor pengguna membuat akun + keanggotaan baru dengan peran default <code>content_editor</code>.
                        Email harus unik dan belum terdaftar; peran <code>super_admin</code>/<code>super</code> ditolak.
                        Akun tidak langsung dapat login tanpa undangan/aktivasi.
                    </div>
                )}

                <FieldShell
                    id="governance-import-csv"
                    label="Data CSV"
                    hint="Baris pertama adalah header. Baris berawalan # diabaikan. Maksimal 5.000 baris data."
                >
                    <textarea
                        id="governance-import-csv"
                        value={rawCsv}
                        onChange={(event) => handleCsvTextChange(event.target.value)}
                        rows={8}
                        placeholder={
                            entity === 'users'
                                ? 'name,email,role_id\nBudi Santoso,budi@example.test,content_editor'
                                : 'Key,Title\nBEA-2026,Beasiswa Unggulan 2026'
                        }
                        className="input-field min-h-[160px] py-2.5 font-mono text-sm leading-relaxed"
                        spellCheck={false}
                        disabled={previewing || committing}
                    />
                </FieldShell>

                {importError ? (
                    <div role="alert" className="alert alert-danger">
                        {importError}
                    </div>
                ) : null}

                <div className="flex flex-wrap items-center gap-2">
                    <Button
                        type="submit"
                        variant="secondary"
                        disabled={previewing || committing || rawCsv.trim() === ''}
                        aria-busy={previewing || undefined}
                    >
                        {previewing ? 'Memuat pratinjau…' : 'Pratinjau'}
                    </Button>
                    {report ? (
                        <span className="text-xs text-muted">
                            Pratinjau terakhir: {report.total_rows.toLocaleString('id-ID')} baris data.
                        </span>
                    ) : null}
                </div>
            </form>

            {report ? (
                <div className="flex flex-col gap-4 border-t border-[var(--border)] pt-5">
                    <div className="flex flex-wrap items-center gap-2">
                        <Badge tone="info">{report.entity === 'masters' ? 'Master data' : 'Pengguna'}</Badge>
                        <span className="text-xs text-muted">
                            Total <strong className="font-mono text-ink">{report.total_rows}</strong> baris
                        </span>
                        <span className="text-xs text-muted">
                            Valid <strong className="font-mono text-ink">{report.valid_rows}</strong>
                        </span>
                        <span className="text-xs text-muted">
                            Tidak valid <strong className="font-mono text-ink">{report.invalid_rows}</strong>
                        </span>
                        <span className="text-xs text-muted">
                            Peringatan <strong className="font-mono text-ink">{report.warnings}</strong>
                        </span>
                    </div>

                    {isStale ? (
                        <div role="alert" className="alert alert-warning">
                            Target atau data berubah setelah pratinjau. Jalankan <strong>Pratinjau</strong> ulang
                            sebelum mengimpor.
                        </div>
                    ) : null}
                    {report.invalid_rows > 0 ? (
                        <div role="alert" className="alert alert-danger">
                            Ada {report.invalid_rows} baris tidak valid. Perbaiki data pada CSV lalu jalankan pratinjau
                            ulang; impor diblokir sampai semua baris valid.
                        </div>
                    ) : null}
                    {report.preview_data.length === 0 ? (
                        <div role="alert" className="alert alert-warning">
                            Pratinjau kosong. Pastikan CSV memiliki header dan minimal satu baris data.
                        </div>
                    ) : null}
                    {mastersTargetMissing && entity === 'masters' ? (
                        <div role="alert" className="alert alert-warning">
                            Pilih proyek aktif dan isi judul dataset sebelum mengimpor master data.
                        </div>
                    ) : null}

                    {visibleErrors.length > 0 ? (
                        <div className="flex flex-col gap-2">
                            <h3 className="font-display text-base font-semibold text-ink">
                                Kesalahan baris ({report.errors.length})
                            </h3>
                            <ul className="flex max-h-60 flex-col gap-1.5 overflow-y-auto rounded-[var(--r-md)] border border-[var(--border)] bg-[var(--surface-2)] p-3">
                                {visibleErrors.map((error, index) => (
                                    <li
                                        key={`${error.row}-${error.column}-${index}`}
                                        className="flex flex-wrap items-baseline gap-x-2 gap-y-0.5 text-xs leading-relaxed"
                                    >
                                        <span className="font-mono font-semibold text-[var(--danger-ink)]">
                                            Baris {error.row}
                                        </span>
                                        {error.column ? (
                                            <span className="font-mono text-ink">kolom {error.column}</span>
                                        ) : null}
                                        <span className="text-ink">{error.message}</span>
                                        {error.value ? (
                                            <code className="font-mono text-muted">nilai: {error.value}</code>
                                        ) : null}
                                    </li>
                                ))}
                            </ul>
                            {report.errors.length > MAX_VISIBLE_ERRORS ? (
                                <p className="text-xs text-muted">
                                    Menampilkan {MAX_VISIBLE_ERRORS} dari {report.errors.length} kesalahan.
                                </p>
                            ) : null}
                        </div>
                    ) : null}

                    {visibleRows.length > 0 ? (
                        <div className="flex flex-col gap-2">
                            <h3 className="font-display text-base font-semibold text-ink">
                                Pratinjau data ({visibleRows.length} dari {report.total_rows} baris)
                            </h3>
                            <div className="max-h-[420px] overflow-auto rounded-[var(--r-lg)] border border-[var(--border)]">
                                <table className="w-full text-left">
                                    <thead>
                                        <tr>
                                            <th className="px-3 py-2.5 text-left font-mono text-xs font-semibold text-muted">
                                                #
                                            </th>
                                            {report.headers.map((header) => (
                                                <th
                                                    key={header}
                                                    className="px-3 py-2.5 text-left font-mono text-xs font-semibold whitespace-nowrap text-muted"
                                                >
                                                    {header}
                                                </th>
                                            ))}
                                        </tr>
                                    </thead>
                                    <tbody>
                                        {visibleRows.map((row, rowIndex) => (
                                            <tr key={rowIndex}>
                                                <td className="px-3 py-2 font-mono text-xs text-muted">
                                                    {rowIndex + 2}
                                                </td>
                                                {report.headers.map((header) => (
                                                    <td key={header} className="px-3 py-2 text-sm break-words text-ink">
                                                        {row[header] ?? ''}
                                                    </td>
                                                ))}
                                            </tr>
                                        ))}
                                    </tbody>
                                </table>
                            </div>
                        </div>
                    ) : null}

                    <div className="flex flex-wrap items-center justify-between gap-3">
                        <p className="text-xs leading-relaxed text-muted">
                            {entity === 'masters'
                                ? 'Impor membuat satu dataset baru di proyek terpilih dan mencatat audit bulk_import_committed.'
                                : 'Impor membuat akun dan keanggotaan workspace secara atomik; satu konflik membatalkan semua.'}
                        </p>
                        <Button
                            type="button"
                            variant="primary"
                            onClick={handleCommit}
                            disabled={!canCommit}
                            aria-busy={committing || undefined}
                        >
                            {committing ? 'Mengimpor…' : `Impor ${report.total_rows.toLocaleString('id-ID')} baris`}
                        </Button>
                    </div>
                </div>
            ) : null}
        </section>
    );
}
