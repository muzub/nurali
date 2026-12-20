import { router } from '@inertiajs/react';
import { useMemo, useRef, useState, type ChangeEvent, type DragEvent } from 'react';

import {
    createBridgeToken,
    formatHtmlBytes,
    htmlFileError,
    inspectHtmlSource,
    type HtmlValidationResult,
} from '../../lib/htmlSandbox';
import { firstErrorMessage } from '../../schemas/pages';
import type { HtmlFieldInfo, PageSettings } from '../../types';
import Badge from '../ui/Badge';
import Button from '../ui/Button';
import HtmlSandbox from './HtmlSandbox';
import { PageSection } from './shared';

interface HtmlSandboxUploaderProps {
    assetId: string;
    draftRevision: number;
    settings: PageSettings;
    disabled: boolean;
    dirty: boolean;
}

interface HtmlInspection {
    fileName: string;
    sizeBytes: number;
    html: string;
    result: HtmlValidationResult;
}

const uploadZoneClasses =
    'flex flex-col items-center justify-center gap-2 rounded-[var(--r-md)] border border-dashed border-[var(--border)] bg-[var(--surface-2)] px-4 py-6 text-center transition-colors duration-150';

function HtmlFieldList({ fields }: { fields: HtmlFieldInfo[] }) {
    if (fields.length === 0) {
        return (
            <p className="surface-inset px-3 py-2.5 text-xs leading-relaxed text-muted">
                Tidak ada field input yang terdeteksi. Formulir tetap dapat ditampilkan, tetapi belum dapat mengumpulkan
                jawaban terstruktur.
            </p>
        );
    }
    return (
        <ul className="grid gap-2 sm:grid-cols-2">
            {fields.map((field) => (
                <li key={field.id} className="flex min-w-0 items-start justify-between gap-2 surface-inset px-3 py-2">
                    <div className="min-w-0">
                        <p className="truncate text-xs font-medium text-ink">{field.name}</p>
                        <p className="mt-0.5 truncate font-mono text-xs text-muted">
                            {field.id} · {field.type}
                        </p>
                    </div>
                    <div className="flex shrink-0 flex-wrap justify-end gap-1">
                        {field.required ? <Badge tone="info">Wajib</Badge> : null}
                        {field.sensitive ? <Badge tone="warning">Sensitif</Badge> : null}
                    </div>
                </li>
            ))}
        </ul>
    );
}

export default function HtmlSandboxUploader({
    assetId,
    draftRevision,
    settings,
    disabled,
    dirty,
}: HtmlSandboxUploaderProps) {
    const inputRef = useRef<HTMLInputElement | null>(null);
    const [inspecting, setInspecting] = useState(false);
    const [inspection, setInspection] = useState<HtmlInspection | null>(null);
    const [busy, setBusy] = useState<'saving' | 'activating' | 'deleting' | null>(null);
    const [error, setError] = useState<string | null>(null);
    const [dragOver, setDragOver] = useState(false);
    const [confirmDelete, setConfirmDelete] = useState(false);

    const fields = settings.html_fields ?? [];
    const hasHtml = Boolean(settings.html_source && settings.html_source.trim() !== '');
    const active = Boolean(settings.html_collect);
    const fileName = settings.html_file_name ?? 'index.html';
    const locked = disabled || busy !== null || inspecting;
    const blockedByDirty = dirty && !disabled;
    const actionsDisabled = locked || blockedByDirty;
    const previewToken = useMemo(() => createBridgeToken(), [assetId, draftRevision, settings.html_source]);
    const previewUrl = `/pages/${encodeURIComponent(assetId)}/html/preview?bridge_token=${encodeURIComponent(previewToken)}&v=${draftRevision}`;

    async function inspectFile(file: File | null | undefined) {
        if (!file || locked || blockedByDirty) {
            return;
        }
        setError(null);
        setConfirmDelete(false);
        const localError = htmlFileError(file.name, file.size);
        if (localError) {
            setInspection(null);
            setError(localError);
            return;
        }
        setInspecting(true);
        try {
            const html = await file.text();
            if (html.trim() === '') {
                setInspection(null);
                setError('Berkas HTML kosong.');
                return;
            }
            const result = await inspectHtmlSource(html);
            setInspection({
                fileName: file.name,
                sizeBytes: file.size,
                html,
                result,
            });
        } catch (cause) {
            setInspection(null);
            setError(cause instanceof Error ? cause.message : 'HTML gagal diperiksa. Coba lagi.');
        } finally {
            setInspecting(false);
        }
    }

    function handleInputChange(event: ChangeEvent<HTMLInputElement>) {
        const file = event.target.files?.[0];
        event.target.value = '';
        void inspectFile(file);
    }

    function handleDrop(event: DragEvent<HTMLDivElement>) {
        event.preventDefault();
        setDragOver(false);
        if (actionsDisabled) {
            return;
        }
        const file = event.dataTransfer.files?.[0];
        void inspectFile(file);
    }

    function handleSave() {
        if (!inspection || actionsDisabled) {
            return;
        }
        setBusy('saving');
        setError(null);
        router.post(
            `/pages/${encodeURIComponent(assetId)}/html`,
            {
                expected_revision: draftRevision,
                file_name: inspection.fileName,
                html: inspection.html,
            },
            {
                preserveScroll: true,
                onSuccess: () => {
                    setInspection(null);
                    setError(null);
                },
                onError: (errors) => {
                    setError(firstErrorMessage(errors, 'HTML gagal disimpan. Coba lagi.') ?? 'HTML gagal disimpan.');
                },
                onFinish: () => setBusy(null),
            },
        );
    }

    function handleToggleActive(nextActive: boolean) {
        if (!hasHtml || actionsDisabled) {
            return;
        }
        setBusy('activating');
        setError(null);
        router.post(
            `/pages/${encodeURIComponent(assetId)}/html/activate`,
            { expected_revision: draftRevision, active: nextActive },
            {
                preserveScroll: true,
                onSuccess: () => setError(null),
                onError: (errors) => {
                    setError(
                        firstErrorMessage(errors, 'Status pengumpulan HTML gagal diubah.') ?? 'Status gagal diubah.',
                    );
                },
                onFinish: () => setBusy(null),
            },
        );
    }

    function handleDelete() {
        if (!hasHtml || actionsDisabled) {
            return;
        }
        setBusy('deleting');
        setError(null);
        router.delete(`/pages/${encodeURIComponent(assetId)}/html?expected_revision=${draftRevision}`, {
            preserveScroll: true,
            onSuccess: () => {
                setConfirmDelete(false);
                setInspection(null);
                setError(null);
            },
            onError: (errors) => {
                setConfirmDelete(false);
                setError(firstErrorMessage(errors, 'HTML gagal dihapus.') ?? 'HTML gagal dihapus.');
            },
            onFinish: () => setBusy(null),
        });
    }

    return (
        <PageSection
            title="HTML sandbox"
            description="Unggah halaman HTML mandiri untuk ditampilkan dalam frame terisolasi. Simpan sebagai pratinjau terlebih dahulu, lalu aktifkan pengumpulan jawaban saat siap."
        >
            <div className="flex flex-col gap-4">
                {blockedByDirty ? (
                    <p className="surface-inset px-3 py-2.5 text-xs leading-relaxed text-muted">
                        Simpan draf atau muat ulang halaman sebelum mengubah HTML agar perubahan yang belum disimpan
                        tidak tertimpa.
                    </p>
                ) : null}

                {hasHtml ? (
                    <div className="flex flex-col gap-3">
                        <div className="flex flex-wrap items-start justify-between gap-3">
                            <div className="min-w-0">
                                <div className="flex flex-wrap items-center gap-2">
                                    <p className="font-mono text-sm font-semibold break-all text-ink">{fileName}</p>
                                    <Badge tone={active ? 'success' : 'neutral'}>
                                        {active ? 'Aktif mengumpulkan' : 'Pratinjau'}
                                    </Badge>
                                    <Badge tone="neutral">{fields.length} field</Badge>
                                </div>
                                <p className="mt-1 text-xs leading-relaxed text-muted">
                                    {active
                                        ? 'Pengunjung publik dapat mengirim jawaban dari formulir HTML. Jawaban disimpan dengan ID field html-0, html-1, dan seterusnya.'
                                        : 'Halaman HTML hanya ditampilkan sebagai pratinjau. Aktifkan pengumpulan agar jawaban publik dapat dikirim.'}
                                </p>
                            </div>
                            {!disabled ? (
                                <div className="flex flex-wrap items-center gap-2">
                                    <Button
                                        type="button"
                                        variant={active ? 'secondary' : 'primary'}
                                        size="sm"
                                        onClick={() => handleToggleActive(!active)}
                                        disabled={actionsDisabled}
                                    >
                                        {busy === 'activating'
                                            ? 'Memproses…'
                                            : active
                                              ? 'Jadikan pratinjau'
                                              : 'Aktifkan pengumpulan'}
                                    </Button>
                                    <Button
                                        type="button"
                                        variant="danger"
                                        size="sm"
                                        onClick={() => setConfirmDelete(true)}
                                        disabled={actionsDisabled || confirmDelete}
                                    >
                                        Hapus HTML
                                    </Button>
                                </div>
                            ) : null}
                        </div>

                        {!active ? (
                            <p className="surface-inset px-3 py-2.5 text-xs leading-relaxed text-muted">
                                Mengaktifkan pengumpulan juga menyalakan opsi{' '}
                                <span className="font-medium text-ink">Kumpulkan respons</span> dan menambahkan field
                                non-sensitif ke kolom laporan bersama.
                            </p>
                        ) : null}

                        {confirmDelete ? (
                            <div
                                role="alertdialog"
                                aria-label="Konfirmasi hapus HTML"
                                className="flex flex-col gap-2 alert alert-danger"
                            >
                                <p className="leading-relaxed">
                                    Hapus sumber HTML dari draft? Field HTML dan status pengumpulan akan dihapus dari
                                    halaman ini.
                                </p>
                                <div className="flex flex-wrap items-center gap-2">
                                    <Button
                                        type="button"
                                        variant="danger"
                                        size="sm"
                                        onClick={handleDelete}
                                        disabled={actionsDisabled}
                                    >
                                        {busy === 'deleting' ? 'Menghapus…' : 'Ya, hapus HTML'}
                                    </Button>
                                    <Button
                                        type="button"
                                        variant="ghost"
                                        size="sm"
                                        onClick={() => setConfirmDelete(false)}
                                        disabled={busy === 'deleting'}
                                    >
                                        Batal
                                    </Button>
                                </div>
                            </div>
                        ) : null}

                        <div className="flex flex-col gap-2">
                            <h3 className="text-xs font-semibold text-ink">Field terdeteksi</h3>
                            <HtmlFieldList fields={fields} />
                        </div>

                        <div className="flex flex-col gap-2">
                            <h3 className="text-xs font-semibold text-ink">Pratinjau tersanitasi</h3>
                            <HtmlSandbox
                                frameUrl={previewUrl}
                                token={previewToken}
                                fields={fields}
                                preview
                                autosave={false}
                            />
                            <p className="text-xs leading-relaxed text-muted">
                                Pratinjau berjalan di frame sandbox tanpa akses ke aplikasi. Pengiriman dari pratinjau
                                tidak membuat respons.
                            </p>
                        </div>
                    </div>
                ) : null}

                {!disabled ? (
                    <div className="flex flex-col gap-3">
                        <div className="flex items-center justify-between gap-2">
                            <h3 className="text-xs font-semibold text-ink">
                                {hasHtml ? 'Ganti berkas HTML' : 'Unggah berkas HTML'}
                            </h3>
                            <span className="text-xs text-muted">.htm / .html · maks 500 KB</span>
                        </div>
                        <input
                            ref={inputRef}
                            id={`page-html-upload-${assetId}`}
                            type="file"
                            accept=".htm,.html,text/html"
                            className="sr-only"
                            onChange={handleInputChange}
                            disabled={actionsDisabled}
                        />
                        <div
                            className={`${uploadZoneClasses} ${
                                dragOver ? 'border-[var(--primary)] bg-[var(--surface)]' : ''
                            } ${actionsDisabled ? 'opacity-60' : ''}`}
                            onDragOver={(event) => {
                                event.preventDefault();
                                if (!actionsDisabled) {
                                    setDragOver(true);
                                }
                            }}
                            onDragLeave={() => setDragOver(false)}
                            onDrop={handleDrop}
                        >
                            <p className="text-sm font-medium text-ink">
                                {inspecting ? 'Memeriksa HTML…' : 'Tarik berkas ke sini atau pilih dari perangkat'}
                            </p>
                            <p className="max-w-md text-xs leading-relaxed text-muted">
                                Berkas diperiksa dan disanitasi di server: tag berbahaya, form action, serta URL
                                eksternal dinetralkan sebelum disimpan sebagai pratinjau.
                            </p>
                            <Button
                                type="button"
                                variant="secondary"
                                size="sm"
                                onClick={() => inputRef.current?.click()}
                                disabled={actionsDisabled}
                            >
                                {inspecting ? 'Memeriksa…' : hasHtml ? 'Pilih berkas pengganti' : 'Pilih berkas HTML'}
                            </Button>
                        </div>
                    </div>
                ) : null}

                {inspection ? (
                    <div className="flex flex-col gap-3 rounded-[var(--r-md)] border border-[var(--border)] bg-[var(--surface)] p-4">
                        <div className="flex flex-wrap items-start justify-between gap-2">
                            <div className="min-w-0">
                                <p className="text-sm font-semibold text-ink">Hasil pemeriksaan HTML</p>
                                <p className="mt-0.5 font-mono text-xs break-all text-muted">
                                    {inspection.fileName} · {formatHtmlBytes(inspection.sizeBytes)} ·{' '}
                                    {inspection.result.fields.length} field · {inspection.result.form_count} form
                                </p>
                            </div>
                            <div className="flex flex-wrap gap-2">
                                <Badge tone={inspection.result.has_inputs ? 'info' : 'neutral'}>
                                    {inspection.result.has_inputs ? 'Memiliki input' : 'Tanpa input'}
                                </Badge>
                                <Badge tone="neutral">{formatHtmlBytes(inspection.result.size_bytes)} bersih</Badge>
                            </div>
                        </div>
                        {inspection.result.warnings && inspection.result.warnings.length > 0 ? (
                            <ul className="surface-inset flex flex-col gap-1 px-3 py-2.5 text-xs text-muted">
                                {inspection.result.warnings.map((warning, index) => (
                                    <li key={`${warning}-${index}`}>{warning}</li>
                                ))}
                            </ul>
                        ) : null}
                        <HtmlFieldList fields={inspection.result.fields} />
                        <div className="flex flex-wrap items-center gap-2">
                            <Button type="button" onClick={handleSave} disabled={actionsDisabled}>
                                {busy === 'saving' ? 'Menyimpan…' : 'Simpan & pratinjau'}
                            </Button>
                            <Button
                                type="button"
                                variant="ghost"
                                onClick={() => {
                                    setInspection(null);
                                    setError(null);
                                }}
                                disabled={busy === 'saving'}
                            >
                                Batalkan
                            </Button>
                        </div>
                    </div>
                ) : null}

                {error ? (
                    <p role="alert" className="alert alert-danger">
                        {error}
                    </p>
                ) : null}
            </div>
        </PageSection>
    );
}
