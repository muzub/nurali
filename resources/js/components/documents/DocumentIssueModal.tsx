import { usePage } from '@inertiajs/react';
import { useEffect, useRef, useState } from 'react';
import type { FormEvent, KeyboardEvent as ReactKeyboardEvent } from 'react';

import {
    blockedReasonMessage,
    downloadBinaryResponse,
    generateIssueKey,
    isJsonResponse,
    isRecord,
    issueFormatLabel,
    parseErrorResponse,
    parseIssueError,
    parseVerifiedRows,
    readJson,
    validateVerifiedRows,
} from '../../lib/documentIssuance';
import { openPrintWindow, renderIssueHtml } from '../../lib/documentPrint';
import { formatDate } from '../../lib/format';
import type {
    IssueDocumentRequest,
    IssueResponse,
    IssuedDocument,
    SharedPageProps,
    SignatoryPreset,
    SubmissionDocumentsView,
} from '../../types';
import Badge from '../ui/Badge';
import Button from '../ui/Button';
import EmptyState from '../ui/EmptyState';
import { FieldShell, TextareaField, TextField } from '../ui/Field';
import DocumentPaperPreview from './DocumentPaperPreview';
import { DocumentCheckbox, DocumentSection, documentCardClasses, documentSelectClasses } from './shared';

type IssueDocumentFormat = 'print' | 'docx';

const DOCX_ACCEPT_HEADER = 'application/vnd.openxmlformats-officedocument.wordprocessingml.document, application/json';

const FORMAT_OPTIONS: ReadonlyArray<{ value: IssueDocumentFormat; label: string; description: string }> = [
    {
        value: 'print',
        label: 'Cetak / Print',
        description: 'Tampilkan pratinjau kertas di layar lalu cetak dari browser.',
    },
    {
        value: 'docx',
        label: 'Word (.docx)',
        description: 'Mengunduh berkas Word (.docx) sesuai template dan pengaturan.',
    },
];

interface IssueFormValues {
    templateId: string;
    autoLetterNumber: boolean;
    letterNumber: string;
    letterDate: string;
    issueCity: string;
    signerName: string;
    signerTitle: string;
    signerNip: string;
    confirmSignatureImage: boolean;
    verifiedRowsText: string;
}

interface DocumentIssueModalProps {
    assetId: string;
    submissionId: string;
    pageTitle?: string;
    submissionReceipt?: string;
    onClose: () => void;
}

function emptyFormValues(): IssueFormValues {
    return {
        templateId: '',
        autoLetterNumber: true,
        letterNumber: '',
        letterDate: '',
        issueCity: '',
        signerName: '',
        signerTitle: '',
        signerNip: '',
        confirmSignatureImage: false,
        verifiedRowsText: '',
    };
}

function createInitialState(view: SubmissionDocumentsView): { form: IssueFormValues; presetId: string } {
    const templates = Array.isArray(view.templates) ? view.templates : [];
    const recommended = templates.find((template) => template.id === view.recommended_template_id) ?? null;
    const signatories = Array.isArray(view.settings?.default_signatories) ? view.settings.default_signatories : [];
    const defaultSignatory = signatories.find((signatory) => signatory.is_default) ?? null;

    return {
        form: {
            templateId: recommended?.id ?? templates[0]?.id ?? '',
            autoLetterNumber: true,
            letterNumber: '',
            letterDate: '',
            issueCity: view.settings?.default_city ?? '',
            signerName: defaultSignatory?.signer_name ?? '',
            signerTitle: defaultSignatory?.role_title ?? '',
            signerNip: defaultSignatory?.signer_nip ?? '',
            confirmSignatureImage: false,
            verifiedRowsText: '',
        },
        presetId: defaultSignatory?.id ?? '',
    };
}

function isSubmissionDocumentsView(value: unknown): value is SubmissionDocumentsView {
    return (
        isRecord(value) &&
        Array.isArray(value.templates) &&
        Array.isArray(value.issued_documents) &&
        isRecord(value.settings)
    );
}

function isIssueResponse(value: unknown): value is IssueResponse {
    return isRecord(value) && Array.isArray(value.rendered_blocks) && isRecord(value.template);
}

function signatoryOptionLabel(preset: SignatoryPreset): string {
    const label = (preset.label ?? '').trim() || (preset.role_title ?? '').trim() || 'Preset';
    const name = (preset.signer_name ?? '').trim();

    return name !== '' && name !== label ? `${label} — ${name}` : label;
}

export default function DocumentIssueModal({
    assetId,
    submissionId,
    pageTitle,
    submissionReceipt,
    onClose,
}: DocumentIssueModalProps) {
    const page = usePage<SharedPageProps>();
    const workspaceName = page.props.auth?.user?.workspace_name ?? '';
    const basePath = `/responses/${encodeURIComponent(assetId)}/${encodeURIComponent(submissionId)}/documents`;

    const [view, setView] = useState<SubmissionDocumentsView | null>(null);
    const [loading, setLoading] = useState(true);
    const [loadError, setLoadError] = useState<string | null>(null);
    const [reloadToken, setReloadToken] = useState(0);
    const [format, setFormat] = useState<IssueDocumentFormat>('print');

    const [form, setForm] = useState<IssueFormValues>(emptyFormValues);
    const [signatoryPresetId, setSignatoryPresetId] = useState('');
    const [settingsRevision, setSettingsRevision] = useState(0);
    const [clientErrors, setClientErrors] = useState<Record<string, string>>({});
    const [serverErrors, setServerErrors] = useState<Record<string, string>>({});
    const [previewResponse, setPreviewResponse] = useState<IssueResponse | null>(null);
    const [previewError, setPreviewError] = useState<string | null>(null);
    const [previewStale, setPreviewStale] = useState(false);
    const [previewLoading, setPreviewLoading] = useState(false);
    const [issueError, setIssueError] = useState<string | null>(null);
    const [issueLoading, setIssueLoading] = useState(false);
    const [issuedRecord, setIssuedRecord] = useState<IssuedDocument | null>(null);
    const [successMessage, setSuccessMessage] = useState<string | null>(null);
    const [errorReload, setErrorReload] = useState(false);
    const [printError, setPrintError] = useState<string | null>(null);

    const dialogRef = useRef<HTMLDivElement | null>(null);
    const issueKeyRef = useRef<string | null>(null);
    const lastIssuePayloadRef = useRef<string | null>(null);

    const busy = previewLoading || issueLoading;

    useEffect(() => {
        let cancelled = false;

        issueKeyRef.current = null;
        lastIssuePayloadRef.current = null;

        setLoading(true);
        setLoadError(null);
        setView(null);
        setFormat('print');
        setForm(emptyFormValues());
        setSignatoryPresetId('');
        setSettingsRevision(0);
        setClientErrors({});
        setServerErrors({});
        setPreviewResponse(null);
        setPreviewError(null);
        setPreviewStale(false);
        setPreviewLoading(false);
        setIssueError(null);
        setIssueLoading(false);
        setIssuedRecord(null);
        setSuccessMessage(null);
        setErrorReload(false);
        setPrintError(null);

        async function load() {
            try {
                const response = await fetch(basePath, {
                    method: 'GET',
                    credentials: 'same-origin',
                    headers: { Accept: 'application/json' },
                    cache: 'no-store',
                });
                const body = await readJson(response);

                if (cancelled) {
                    return;
                }

                if (!response.ok) {
                    const apiError = parseIssueError(response.status, body, 'Gagal memuat data dokumen.');
                    setLoadError(apiError.message);
                    return;
                }

                if (!isSubmissionDocumentsView(body)) {
                    setLoadError('Respons server tidak valid. Silakan coba lagi.');
                    return;
                }

                const initial = createInitialState(body);
                setView(body);
                setForm(initial.form);
                setSignatoryPresetId(initial.presetId);
                setSettingsRevision(
                    typeof body.settings.revision === 'number' && Number.isFinite(body.settings.revision)
                        ? body.settings.revision
                        : 0,
                );
            } catch {
                if (!cancelled) {
                    setLoadError('Tidak dapat terhubung ke server. Periksa koneksi lalu coba lagi.');
                }
            } finally {
                if (!cancelled) {
                    setLoading(false);
                }
            }
        }

        void load();

        return () => {
            cancelled = true;
        };
    }, [basePath, reloadToken]);

    useEffect(() => {
        dialogRef.current?.focus();
    }, []);

    useEffect(() => {
        function handleKeyDown(event: KeyboardEvent) {
            if (event.key === 'Escape') {
                event.preventDefault();
                onClose();
            }
        }

        document.addEventListener('keydown', handleKeyDown);
        const previousOverflow = document.body.style.overflow;
        document.body.style.overflow = 'hidden';

        return () => {
            document.removeEventListener('keydown', handleKeyDown);
            document.body.style.overflow = previousOverflow;
        };
    }, [onClose]);

    const templates = Array.isArray(view?.templates) ? view.templates : [];
    const blocked = Boolean(view?.blocked_reason);
    const selectedTemplate = templates.find((template) => template.id === form.templateId) ?? null;
    const templateBlocks = Array.isArray(selectedTemplate?.blocks) ? selectedTemplate.blocks : [];
    const hasSignatureBlock = templateBlocks.some((block) => block.type === 'signature');
    const needsSignatureConfirm = templateBlocks.some(
        (block) => block.type === 'signature' && (block.signature_image_asset_id ?? '').trim() !== '',
    );
    const verifiedGridBlock =
        templateBlocks.find((block) => block.type === 'grid_table' && block.use_verified_rows === true) ?? null;
    const expectedVerifiedColumns = Array.isArray(verifiedGridBlock?.columns) ? verifiedGridBlock.columns.length : 0;
    const verifiedRows = parseVerifiedRows(form.verifiedRowsText);

    const issuedDocuments = Array.isArray(view?.issued_documents) ? view.issued_documents : [];
    const history =
        issuedRecord && !issuedDocuments.some((document) => document.id === issuedRecord.id)
            ? [issuedRecord, ...issuedDocuments]
            : issuedDocuments;

    const actionError = issueError ?? previewError;
    const signatories = Array.isArray(view?.settings?.default_signatories) ? view.settings.default_signatories : [];
    const suggestedLetterNumber = (view?.suggested_letter_number ?? '').trim();
    const requiresLetterNumber = Boolean(view?.settings?.require_letter_number);
    const numberPlaceholder =
        suggestedLetterNumber !== ''
            ? suggestedLetterNumber
            : !requiresLetterNumber
              ? 'Kosongkan untuk memakai nomor tanda terima'
              : 'Nomor surat';
    const verifiedPlaceholder =
        expectedVerifiedColumns >= 2
            ? Array.from({ length: expectedVerifiedColumns }, (_, index) => `Kolom ${index + 1}`).join('\t')
            : 'Sel 1\tSel 2';

    function fieldError(key: string): string | undefined {
        return clientErrors[key] ?? serverErrors[key];
    }

    function handleDialogKeyDown(event: ReactKeyboardEvent<HTMLDivElement>) {
        if (event.key !== 'Tab') {
            return;
        }

        const root = dialogRef.current;

        if (!root) {
            return;
        }

        const focusable = root.querySelectorAll<HTMLElement>(
            'a[href], button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])',
        );

        if (focusable.length === 0) {
            return;
        }

        const first = focusable[0];
        const last = focusable[focusable.length - 1];

        if (!first || !last) {
            return;
        }

        if (event.shiftKey) {
            if (document.activeElement === first || document.activeElement === root) {
                event.preventDefault();
                last.focus();
            }
        } else if (document.activeElement === last) {
            event.preventDefault();
            first.focus();
        }
    }

    function updateForm(patch: Partial<IssueFormValues>) {
        setForm((previous) => ({ ...previous, ...patch }));
        setClientErrors({});
        setServerErrors({});
        setPreviewError(null);
        setIssueError(null);
        setErrorReload(false);
        setPrintError(null);

        if (previewResponse !== null) {
            setPreviewStale(true);
        }
    }

    function handleFormatChange(nextFormat: IssueDocumentFormat) {
        if (busy || nextFormat === format) {
            return;
        }

        setFormat(nextFormat);
        setClientErrors({});
        setServerErrors({});
        setPreviewError(null);
        setIssueError(null);
        setErrorReload(false);
        setPrintError(null);
    }

    function handleTemplateChange(value: string) {
        updateForm({ templateId: value, confirmSignatureImage: false });
    }

    function handlePresetChange(value: string) {
        setSignatoryPresetId(value);

        if (value === '') {
            updateForm({});
            return;
        }

        const preset = signatories.find((item) => item.id === value) ?? null;

        if (!preset) {
            updateForm({});
            return;
        }

        updateForm({
            signerName: preset.signer_name ?? '',
            signerTitle: preset.role_title ?? '',
            signerNip: preset.signer_nip ?? '',
        });
    }

    function buildBasePayload(recordIssuance: boolean): IssueDocumentRequest {
        const payload: IssueDocumentRequest = {
            format,
            record_issuance: recordIssuance,
            template_id: form.templateId || null,
            auto_letter_number: form.autoLetterNumber,
            confirm_signature_image: recordIssuance ? form.confirmSignatureImage : false,
        };

        if (!form.autoLetterNumber) {
            const letterNumber = form.letterNumber.trim();

            if (letterNumber !== '') {
                payload.letter_number = letterNumber;
            }
        }

        const letterDate = form.letterDate.trim();

        if (letterDate !== '') {
            payload.letter_date = letterDate;
        }

        const issueCity = form.issueCity.trim();

        if (issueCity !== '') {
            payload.issue_city = issueCity;
        }

        const signerName = form.signerName.trim();

        if (signerName !== '') {
            payload.signer_name = signerName;
        }

        const signerTitle = form.signerTitle.trim();

        if (signerTitle !== '') {
            payload.signer_title = signerTitle;
        }

        const signerNip = form.signerNip.trim();

        if (signerNip !== '') {
            payload.signer_nip = signerNip;
        }

        if (verifiedGridBlock && verifiedRows.length > 0) {
            payload.verified_rows = verifiedRows;
        }

        if (recordIssuance) {
            payload.expected_settings_revision = settingsRevision;
        }

        return payload;
    }

    async function refreshView() {
        try {
            const response = await fetch(basePath, {
                method: 'GET',
                credentials: 'same-origin',
                headers: { Accept: 'application/json' },
                cache: 'no-store',
            });
            const body = await readJson(response);

            if (!response.ok || !isSubmissionDocumentsView(body)) {
                return;
            }

            setView(body);

            if (typeof body.settings.revision === 'number' && Number.isFinite(body.settings.revision)) {
                setSettingsRevision(body.settings.revision);
            }
        } catch {
            // Keep the previous view; the newly issued record is still appended locally.
        }
    }

    async function handlePreview() {
        if (busy || !view || blocked) {
            return;
        }

        setPreviewError(null);
        setIssueError(null);
        setErrorReload(false);
        setPrintError(null);

        const errors: Record<string, string> = {};

        if (!selectedTemplate) {
            errors.template_id = 'Pilih template terlebih dahulu.';
        } else {
            const rowIssue = validateVerifiedRows(verifiedRows, expectedVerifiedColumns);

            if (rowIssue) {
                errors.verified_rows = rowIssue;
            }
        }

        setClientErrors(errors);
        setServerErrors({});

        if (Object.keys(errors).length > 0) {
            return;
        }

        setPreviewLoading(true);
        const isDocx = format === 'docx';

        try {
            const response = await fetch(basePath, {
                method: 'POST',
                credentials: 'same-origin',
                headers: {
                    Accept: isDocx ? DOCX_ACCEPT_HEADER : 'application/json',
                    'Content-Type': 'application/json',
                },
                body: JSON.stringify(buildBasePayload(false)),
            });

            if (isDocx) {
                if (!response.ok) {
                    const apiError = await parseErrorResponse(response, 'Gagal membuat pratinjau Word.');
                    setPreviewError(apiError.message);
                    setErrorReload(apiError.reloadRecommended);
                    setServerErrors(apiError.fieldErrors);
                    return;
                }

                if (isJsonResponse(response)) {
                    const body = await readJson(response);
                    const apiError = parseIssueError(
                        response.status,
                        body,
                        'Respons server tidak valid. Silakan coba lagi.',
                    );
                    setPreviewError(apiError.message);
                    setErrorReload(apiError.reloadRecommended);
                    setServerErrors(apiError.fieldErrors);
                    return;
                }

                await downloadBinaryResponse(response, 'preview.docx');
                return;
            }

            const body = await readJson(response);

            if (!response.ok) {
                const apiError = parseIssueError(response.status, body, 'Gagal membuat pratinjau dokumen.');
                setPreviewError(apiError.message);
                setErrorReload(apiError.reloadRecommended);
                setServerErrors(apiError.fieldErrors);
                return;
            }

            if (!isIssueResponse(body)) {
                setPreviewError('Respons server tidak valid. Silakan coba lagi.');
                return;
            }

            setPreviewResponse(body);
            setPreviewStale(false);

            if (typeof body.settings_revision === 'number' && Number.isFinite(body.settings_revision)) {
                setSettingsRevision(body.settings_revision);
            }
        } catch {
            setPreviewError(
                isDocx
                    ? 'Gagal membuat pratinjau Word. Periksa koneksi lalu coba lagi.'
                    : 'Tidak dapat terhubung ke server. Periksa koneksi lalu coba lagi.',
            );
        } finally {
            setPreviewLoading(false);
        }
    }

    function validateRecording(): Record<string, string> {
        const errors: Record<string, string> = {};

        if (!selectedTemplate) {
            errors.template_id = 'Pilih template terlebih dahulu.';
        }

        if (!form.autoLetterNumber && requiresLetterNumber && form.letterNumber.trim() === '') {
            errors.letter_number = 'Nomor surat wajib diisi.';
        }

        if (hasSignatureBlock) {
            if (form.signerName.trim() === '') {
                errors.signer_name = 'Nama penandatangan wajib diisi.';
            }

            if (form.signerTitle.trim() === '') {
                errors.signer_title = 'Jabatan penandatangan wajib diisi.';
            }
        }

        if (needsSignatureConfirm && !form.confirmSignatureImage) {
            errors.confirm_signature_image = 'Konfirmasi gambar tanda tangan terlebih dahulu.';
        }

        if (verifiedGridBlock) {
            if (verifiedRows.length === 0) {
                errors.verified_rows = 'Isi minimal satu baris terverifikasi.';
            } else {
                const rowIssue = validateVerifiedRows(verifiedRows, expectedVerifiedColumns);

                if (rowIssue) {
                    errors.verified_rows = rowIssue;
                }
            }
        } else {
            const rowIssue = validateVerifiedRows(verifiedRows, expectedVerifiedColumns);

            if (rowIssue) {
                errors.verified_rows = rowIssue;
            }
        }

        return errors;
    }

    async function handleIssue() {
        if (busy || !view || blocked) {
            return;
        }

        setIssueError(null);
        setPreviewError(null);
        setErrorReload(false);
        setPrintError(null);

        const errors = validateRecording();
        setClientErrors(errors);
        setServerErrors({});

        if (Object.keys(errors).length > 0) {
            return;
        }

        setIssueLoading(true);
        const isDocx = format === 'docx';

        try {
            const basePayload = buildBasePayload(true);
            const serialized = JSON.stringify(basePayload);

            if (issueKeyRef.current === null || lastIssuePayloadRef.current !== serialized) {
                issueKeyRef.current = generateIssueKey();
                lastIssuePayloadRef.current = serialized;
            }

            const payload: IssueDocumentRequest = {
                ...basePayload,
                issue_key: issueKeyRef.current,
            };
            const response = await fetch(basePath, {
                method: 'POST',
                credentials: 'same-origin',
                headers: {
                    Accept: isDocx ? DOCX_ACCEPT_HEADER : 'application/json',
                    'Content-Type': 'application/json',
                },
                body: JSON.stringify(payload),
            });

            if (isDocx) {
                if (!response.ok) {
                    const apiError = await parseErrorResponse(response, 'Gagal menerbitkan dokumen Word.');
                    setIssueError(apiError.message);
                    setErrorReload(apiError.reloadRecommended);
                    setServerErrors(apiError.fieldErrors);
                    return;
                }

                if (isJsonResponse(response)) {
                    const body = await readJson(response);
                    const apiError = parseIssueError(
                        response.status,
                        body,
                        'Respons server tidak valid. Silakan coba lagi.',
                    );
                    setIssueError(apiError.message);
                    setErrorReload(apiError.reloadRecommended);
                    setServerErrors(apiError.fieldErrors);
                    return;
                }

                const { fileName, recordId } = await downloadBinaryResponse(response, 'document.docx');
                const issuedNumber = !form.autoLetterNumber ? form.letterNumber.trim() : suggestedLetterNumber;
                const details = [
                    issuedNumber !== '' ? `nomor ${issuedNumber}` : null,
                    recordId !== null ? `ID rekaman ${recordId}` : null,
                ].filter((part): part is string => part !== null);

                setSuccessMessage(
                    `Dokumen Word diunduh: ${fileName}${details.length > 0 ? ` (${details.join(' · ')})` : ''}`,
                );
                issueKeyRef.current = null;
                lastIssuePayloadRef.current = null;
                setClientErrors({});
                setServerErrors({});
                void refreshView();
                return;
            }

            const body = await readJson(response);

            if (!response.ok) {
                const apiError = parseIssueError(response.status, body, 'Gagal menerbitkan dokumen.');
                setIssueError(apiError.message);
                setErrorReload(apiError.reloadRecommended);
                setServerErrors(apiError.fieldErrors);
                return;
            }

            if (!isIssueResponse(body)) {
                setIssueError('Respons server tidak valid. Silakan coba lagi.');
                return;
            }

            const record = body.record ?? null;
            const issuedNumber =
                record?.letter_number || body.variables?.letter_number || form.letterNumber.trim() || '—';

            setPreviewResponse(body);
            setPreviewStale(false);
            setIssuedRecord(record);
            setSuccessMessage(`Dokumen diterbitkan: ${issuedNumber}`);

            if (typeof body.settings_revision === 'number' && Number.isFinite(body.settings_revision)) {
                setSettingsRevision(body.settings_revision);
            }

            issueKeyRef.current = null;
            lastIssuePayloadRef.current = null;
            setClientErrors({});
            setServerErrors({});
            void refreshView();
        } catch {
            setIssueError(
                isDocx
                    ? 'Gagal mengunduh dokumen Word. Periksa koneksi lalu coba lagi.'
                    : 'Tidak dapat terhubung ke server. Periksa koneksi lalu coba lagi.',
            );
        } finally {
            setIssueLoading(false);
        }
    }

    function handlePrint() {
        if (!previewResponse) {
            return;
        }

        setPrintError(null);
        const html = renderIssueHtml(previewResponse, {
            pageTitle: pageTitle?.trim() || undefined,
            workspaceName: workspaceName.trim() || undefined,
        });
        const opened = openPrintWindow(html);

        if (!opened) {
            setPrintError('Popup diblokir browser. Izinkan popup untuk mencetak dokumen.');
        }
    }

    function handleFormSubmit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
    }

    return (
        <div
            className="fixed inset-0 z-50 flex items-center justify-center bg-ink/50 p-0 sm:p-4"
            onMouseDown={(event) => {
                if (event.target === event.currentTarget) {
                    onClose();
                }
            }}
        >
            <div
                ref={dialogRef}
                role="dialog"
                aria-modal="true"
                aria-labelledby="document-issue-title"
                tabIndex={-1}
                onKeyDown={handleDialogKeyDown}
                className="relative flex h-full w-full max-w-6xl flex-col overflow-hidden border border-line bg-canvas shadow-2xl outline-none sm:h-[92vh] sm:rounded-2xl"
            >
                <header className="flex shrink-0 flex-wrap items-start justify-between gap-3 border-b border-line bg-white px-4 py-3.5 sm:px-6">
                    <div className="min-w-0">
                        <h2
                            id="document-issue-title"
                            className="font-display text-lg font-extrabold tracking-tight text-ink"
                        >
                            Terbitkan Dokumen
                        </h2>
                        <p className="mt-0.5 text-xs break-words text-muted">
                            {pageTitle?.trim() ? (
                                <>
                                    <span className="font-medium text-ink/80">{pageTitle.trim()}</span> ·{' '}
                                </>
                            ) : null}
                            <span>
                                Receipt{' '}
                                <span className="font-mono text-ink/80">
                                    {submissionReceipt?.trim() || submissionId}
                                </span>
                            </span>
                        </p>
                    </div>
                    <Button
                        type="button"
                        variant="secondary"
                        size="sm"
                        onClick={onClose}
                        aria-label="Tutup modal terbitkan dokumen"
                    >
                        Tutup
                    </Button>
                </header>

                <div className="min-h-0 flex-1 overflow-y-auto px-4 py-5 sm:px-6">
                    {loading ? (
                        <div
                            role="status"
                            className="flex flex-col items-center justify-center gap-3 py-16 text-sm text-muted"
                        >
                            <span
                                className="h-6 w-6 animate-spin rounded-full border-2 border-line border-t-primary"
                                aria-hidden="true"
                            />
                            <span>Memuat data dokumen…</span>
                        </div>
                    ) : loadError ? (
                        <div className="flex flex-col items-start gap-3">
                            <div
                                role="alert"
                                className="w-full rounded-xl border border-rose-200 bg-rose-50 px-4 py-3 text-sm text-rose-800"
                            >
                                {loadError}
                            </div>
                            <Button
                                type="button"
                                variant="secondary"
                                size="sm"
                                onClick={() => setReloadToken((token) => token + 1)}
                            >
                                Coba lagi
                            </Button>
                        </div>
                    ) : view ? (
                        <div className="flex flex-col gap-5">
                            {blocked ? (
                                <div
                                    role="alert"
                                    className="flex flex-col gap-1 rounded-xl border border-amber-200 bg-amber-50 px-4 py-3 text-amber-900"
                                >
                                    <p className="text-sm font-semibold">Penerbitan dokumen tidak tersedia</p>
                                    <p className="text-xs leading-relaxed">{blockedReasonMessage(view)}</p>
                                </div>
                            ) : null}

                            {successMessage ? (
                                <div
                                    role="status"
                                    className="rounded-xl border border-emerald-200 bg-emerald-50 px-4 py-3 text-sm text-emerald-900"
                                >
                                    {successMessage}
                                </div>
                            ) : null}

                            {!blocked && templates.length === 0 ? (
                                <div className="rounded-2xl border border-line bg-white p-5 shadow-[0_1px_2px_rgba(38,51,42,0.04)]">
                                    <p className="text-sm font-semibold text-ink">
                                        Belum ada template aktif untuk halaman ini.
                                    </p>
                                    <p className="mt-1 text-xs leading-relaxed text-muted">
                                        Tambahkan template aktif di menu Documents untuk halaman ini sebelum menerbitkan
                                        dokumen.
                                    </p>
                                </div>
                            ) : null}

                            {!blocked && templates.length > 0 ? (
                                <div className="grid items-start gap-5 xl:grid-cols-[minmax(0,1fr)_minmax(0,1fr)]">
                                    <form onSubmit={handleFormSubmit} className="flex min-w-0 flex-col gap-5">
                                        <DocumentSection
                                            title="Format dokumen"
                                            description="Pilih keluaran yang diinginkan. Word mengunduh berkas .docx; Cetak menampilkan pratinjau kertas untuk dicetak."
                                        >
                                            <div className="flex flex-col gap-3">
                                                <fieldset>
                                                    <legend className="sr-only">Format dokumen</legend>
                                                    <div className="grid gap-3 sm:grid-cols-2">
                                                        {FORMAT_OPTIONS.map((option) => (
                                                            <label
                                                                key={option.value}
                                                                htmlFor={`issue-format-${option.value}`}
                                                                className={`flex items-start gap-2.5 rounded-xl border px-3 py-2.5 transition-colors focus-within:outline-2 focus-within:outline-offset-2 focus-within:outline-focus ${
                                                                    format === option.value
                                                                        ? 'border-primary bg-primary/5'
                                                                        : 'border-line bg-canvas/50 hover:border-focus'
                                                                } ${
                                                                    busy
                                                                        ? 'cursor-not-allowed opacity-60'
                                                                        : 'cursor-pointer'
                                                                }`}
                                                            >
                                                                <input
                                                                    id={`issue-format-${option.value}`}
                                                                    type="radio"
                                                                    name="issue-format"
                                                                    value={option.value}
                                                                    checked={format === option.value}
                                                                    onChange={() => handleFormatChange(option.value)}
                                                                    disabled={busy}
                                                                    className="mt-0.5 h-4 w-4 shrink-0 accent-primary focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus"
                                                                />
                                                                <span className="flex min-w-0 flex-col">
                                                                    <span className="text-sm font-medium text-ink">
                                                                        {option.label}
                                                                    </span>
                                                                    <span className="text-xs leading-relaxed text-muted">
                                                                        {option.description}
                                                                    </span>
                                                                </span>
                                                            </label>
                                                        ))}
                                                    </div>
                                                </fieldset>

                                                {format === 'docx' ? (
                                                    <div className="flex flex-col gap-1.5 rounded-xl border border-line/70 bg-canvas/50 px-3 py-2.5 text-xs text-muted">
                                                        <p className="leading-relaxed">
                                                            DOCX mengikuti template &amp; pengaturan (A4/F4, font,
                                                            margin); gambar tanda tangan/gambar hanya placeholder teks
                                                            (belum ada file library).
                                                        </p>
                                                        {view.settings.allow_docx_export === false ? (
                                                            <p className="leading-relaxed text-amber-700">
                                                                Ekspor Word dinonaktifkan untuk halaman ini.
                                                                {view.settings.allow_docx_preview_when_disabled
                                                                    ? ' Pratinjau Word masih diizinkan.'
                                                                    : ' Pratinjau dan ekspor Word akan ditolak server.'}
                                                            </p>
                                                        ) : null}
                                                    </div>
                                                ) : null}
                                            </div>
                                        </DocumentSection>

                                        <DocumentSection
                                            title="Template"
                                            description="Pilih template dokumen yang akan digunakan untuk submisi ini."
                                        >
                                            <div className="flex flex-col gap-3">
                                                <FieldShell
                                                    id="issue-template"
                                                    label="Template dokumen"
                                                    error={fieldError('template_id')}
                                                >
                                                    <select
                                                        id="issue-template"
                                                        value={form.templateId}
                                                        onChange={(event) => handleTemplateChange(event.target.value)}
                                                        className={documentSelectClasses}
                                                        disabled={busy}
                                                        aria-invalid={fieldError('template_id') ? true : undefined}
                                                        aria-describedby={
                                                            fieldError('template_id')
                                                                ? 'issue-template-error'
                                                                : undefined
                                                        }
                                                    >
                                                        {templates.map((template) => (
                                                            <option key={template.id} value={template.id}>
                                                                {template.name}
                                                                {template.is_default ? ' · Default' : ''}
                                                            </option>
                                                        ))}
                                                    </select>
                                                </FieldShell>

                                                {selectedTemplate ? (
                                                    <div className="flex flex-col gap-2 rounded-xl border border-line/70 bg-canvas/50 px-3 py-2.5 text-xs text-muted">
                                                        <div className="flex flex-wrap items-center gap-x-2 gap-y-1.5">
                                                            {selectedTemplate.id === view.recommended_template_id ? (
                                                                <Badge tone="success">Direkomendasikan</Badge>
                                                            ) : null}
                                                            <Badge tone="info">
                                                                {selectedTemplate.page_size || 'A4'}
                                                            </Badge>
                                                            <span>{templateBlocks.length} blok</span>
                                                            <span>
                                                                · Letterhead{' '}
                                                                {selectedTemplate.letterhead_source === 'custom'
                                                                    ? 'kustom'
                                                                    : 'workspace'}
                                                            </span>
                                                            <span>· Revisi {selectedTemplate.revision}</span>
                                                        </div>
                                                        <p className="text-[11px]">
                                                            Font {selectedTemplate.font_family || 'Times New Roman'} ·{' '}
                                                            {selectedTemplate.font_size_pt || 12} pt
                                                        </p>
                                                        {view.matched_rule_summary?.trim() ? (
                                                            <p className="text-[11px] leading-relaxed">
                                                                Rekomendasi: {view.matched_rule_summary.trim()}
                                                            </p>
                                                        ) : null}
                                                    </div>
                                                ) : (
                                                    <p className="rounded-xl border border-dashed border-line bg-canvas/50 px-3 py-2.5 text-xs text-muted">
                                                        Pilih template untuk melihat ringkasannya.
                                                    </p>
                                                )}
                                            </div>
                                        </DocumentSection>

                                        <DocumentSection
                                            title="Nomor & tanggal"
                                            description="Atur nomor surat, tanggal, dan kota penerbitan."
                                        >
                                            <div className="flex flex-col gap-4">
                                                <DocumentCheckbox
                                                    id="issue-auto-letter-number"
                                                    label="Nomor otomatis"
                                                    description="Nomor surat dibuat otomatis oleh sistem."
                                                    checked={form.autoLetterNumber}
                                                    onChange={(checked) => updateForm({ autoLetterNumber: checked })}
                                                    disabled={busy}
                                                />
                                                <div className="grid gap-4 sm:grid-cols-2">
                                                    <TextField
                                                        id="issue-letter-number"
                                                        label="Nomor surat"
                                                        value={form.letterNumber}
                                                        onChange={(event) =>
                                                            updateForm({ letterNumber: event.target.value })
                                                        }
                                                        disabled={busy || form.autoLetterNumber}
                                                        placeholder={numberPlaceholder}
                                                        error={fieldError('letter_number')}
                                                        hint={
                                                            form.autoLetterNumber
                                                                ? suggestedLetterNumber !== ''
                                                                    ? `Saran nomor otomatis: ${suggestedLetterNumber}`
                                                                    : 'Nomor surat akan dibuat otomatis.'
                                                                : requiresLetterNumber
                                                                  ? 'Nomor surat wajib diisi.'
                                                                  : 'Opsional; kosongkan untuk memakai nomor tanda terima.'
                                                        }
                                                        autoComplete="off"
                                                    />
                                                    <TextField
                                                        id="issue-letter-date"
                                                        label="Tanggal surat"
                                                        value={form.letterDate}
                                                        onChange={(event) =>
                                                            updateForm({ letterDate: event.target.value })
                                                        }
                                                        disabled={busy}
                                                        placeholder="Otomatis (tanggal hari ini)"
                                                        error={fieldError('letter_date')}
                                                        hint="Kosongkan untuk otomatis memakai tanggal hari ini."
                                                        autoComplete="off"
                                                    />
                                                </div>
                                                <TextField
                                                    id="issue-city"
                                                    label="Kota penerbitan"
                                                    value={form.issueCity}
                                                    onChange={(event) => updateForm({ issueCity: event.target.value })}
                                                    disabled={busy}
                                                    placeholder="Kota"
                                                    error={fieldError('issue_city')}
                                                    autoComplete="off"
                                                />
                                            </div>
                                        </DocumentSection>

                                        <DocumentSection
                                            title="Penanda tangan"
                                            description="Isi nama dan jabatan penanda tangan yang tercetak pada dokumen."
                                        >
                                            <div className="flex flex-col gap-4">
                                                {signatories.length > 0 ? (
                                                    <FieldShell
                                                        id="issue-signer-preset"
                                                        label="Preset penanda tangan"
                                                        hint="Pilih untuk mengisi otomatis nama, jabatan, dan NIP."
                                                    >
                                                        <select
                                                            id="issue-signer-preset"
                                                            value={signatoryPresetId}
                                                            onChange={(event) => handlePresetChange(event.target.value)}
                                                            className={documentSelectClasses}
                                                            disabled={busy}
                                                        >
                                                            <option value="">Pilih dari daftar…</option>
                                                            {signatories.map((preset) => (
                                                                <option key={preset.id} value={preset.id}>
                                                                    {signatoryOptionLabel(preset)}
                                                                </option>
                                                            ))}
                                                        </select>
                                                    </FieldShell>
                                                ) : null}

                                                <TextField
                                                    id="issue-signer-title"
                                                    label="Jabatan penandatangan"
                                                    value={form.signerTitle}
                                                    onChange={(event) =>
                                                        updateForm({ signerTitle: event.target.value })
                                                    }
                                                    disabled={busy}
                                                    placeholder="Contoh: Dekan"
                                                    error={fieldError('signer_title')}
                                                    hint={
                                                        hasSignatureBlock
                                                            ? 'Wajib karena template memiliki blok tanda tangan.'
                                                            : undefined
                                                    }
                                                    autoComplete="off"
                                                />

                                                <div className="grid gap-4 sm:grid-cols-2">
                                                    <TextField
                                                        id="issue-signer-name"
                                                        label="Nama penandatangan"
                                                        value={form.signerName}
                                                        onChange={(event) =>
                                                            updateForm({ signerName: event.target.value })
                                                        }
                                                        disabled={busy}
                                                        placeholder="Nama lengkap"
                                                        error={fieldError('signer_name')}
                                                        hint={
                                                            hasSignatureBlock
                                                                ? 'Wajib karena template memiliki blok tanda tangan.'
                                                                : undefined
                                                        }
                                                        autoComplete="off"
                                                    />
                                                    <TextField
                                                        id="issue-signer-nip"
                                                        label="NIP"
                                                        value={form.signerNip}
                                                        onChange={(event) =>
                                                            updateForm({ signerNip: event.target.value })
                                                        }
                                                        disabled={busy}
                                                        placeholder="Opsional"
                                                        error={fieldError('signer_nip')}
                                                        autoComplete="off"
                                                    />
                                                </div>

                                                {needsSignatureConfirm ? (
                                                    <div className="flex flex-col gap-1.5">
                                                        <DocumentCheckbox
                                                            id="issue-confirm-signature-image"
                                                            label="Saya mengonfirmasi gambar tanda tangan yang akan dicetak"
                                                            description="Template ini memuat gambar tanda tangan; konfirmasi diperlukan saat menerbitkan."
                                                            checked={form.confirmSignatureImage}
                                                            onChange={(checked) =>
                                                                updateForm({ confirmSignatureImage: checked })
                                                            }
                                                            disabled={busy}
                                                        />
                                                        {fieldError('confirm_signature_image') ? (
                                                            <p role="alert" className="text-xs text-rose-700">
                                                                {fieldError('confirm_signature_image')}
                                                            </p>
                                                        ) : null}
                                                    </div>
                                                ) : null}
                                            </div>
                                        </DocumentSection>

                                        {verifiedGridBlock ? (
                                            <DocumentSection
                                                title="Baris terverifikasi"
                                                description="Tabel pada template memakai baris terverifikasi."
                                            >
                                                <div className="flex flex-col gap-2">
                                                    <TextareaField
                                                        id="issue-verified-rows"
                                                        label="Baris terverifikasi"
                                                        rows={4}
                                                        value={form.verifiedRowsText}
                                                        onChange={(event) =>
                                                            updateForm({ verifiedRowsText: event.target.value })
                                                        }
                                                        disabled={busy}
                                                        placeholder={verifiedPlaceholder}
                                                        error={fieldError('verified_rows')}
                                                        hint={
                                                            expectedVerifiedColumns > 0
                                                                ? `Satu baris = satu baris tabel; pisahkan ${expectedVerifiedColumns} sel dengan Tab. Wajib minimal 1 baris saat menerbitkan; boleh kosong untuk pratinjau.`
                                                                : 'Satu baris = satu baris tabel; pisahkan sel dengan Tab dan pastikan jumlah sel sama di setiap baris. Wajib minimal 1 baris saat menerbitkan; boleh kosong untuk pratinjau.'
                                                        }
                                                        spellCheck={false}
                                                        className="font-mono text-xs"
                                                    />
                                                    <div className="flex flex-wrap items-center justify-between gap-2 text-[11px] text-muted">
                                                        <span>
                                                            {verifiedRows.length} baris terisi
                                                            {expectedVerifiedColumns > 0
                                                                ? ` · ${expectedVerifiedColumns} kolom diharapkan`
                                                                : ''}
                                                        </span>
                                                        {expectedVerifiedColumns > 0 &&
                                                        Array.isArray(verifiedGridBlock.columns) ? (
                                                            <span className="break-words">
                                                                Kolom: {verifiedGridBlock.columns.join(' | ')}
                                                            </span>
                                                        ) : null}
                                                    </div>
                                                </div>
                                            </DocumentSection>
                                        ) : null}

                                        <div className="flex flex-col gap-3">
                                            {actionError ? (
                                                <div
                                                    role="alert"
                                                    className="flex flex-col gap-2 rounded-xl border border-rose-200 bg-rose-50 px-3 py-2.5 text-xs text-rose-800"
                                                >
                                                    <p className="leading-relaxed">{actionError}</p>
                                                    {errorReload ? (
                                                        <div>
                                                            <Button
                                                                type="button"
                                                                variant="secondary"
                                                                size="sm"
                                                                onClick={() => setReloadToken((token) => token + 1)}
                                                            >
                                                                Muat ulang data
                                                            </Button>
                                                        </div>
                                                    ) : null}
                                                </div>
                                            ) : null}

                                            <div className="flex flex-wrap items-center gap-2">
                                                <Button
                                                    type="button"
                                                    variant="secondary"
                                                    onClick={() => void handlePreview()}
                                                    disabled={busy}
                                                >
                                                    {previewLoading
                                                        ? format === 'docx'
                                                            ? 'Menyiapkan Word…'
                                                            : 'Memuat pratinjau…'
                                                        : format === 'docx'
                                                          ? 'Pratinjau Word'
                                                          : 'Pratinjau'}
                                                </Button>
                                                <Button
                                                    type="button"
                                                    onClick={() => void handleIssue()}
                                                    disabled={busy}
                                                >
                                                    {issueLoading
                                                        ? format === 'docx'
                                                            ? 'Menerbitkan Word…'
                                                            : 'Menerbitkan…'
                                                        : format === 'docx'
                                                          ? 'Terbitkan & Unduh Word'
                                                          : 'Terbitkan & Catat'}
                                                </Button>
                                            </div>
                                            {format === 'docx' ? (
                                                <p className="text-[11px] leading-relaxed text-muted">
                                                    Pratinjau Word mengunduh file .docx tanpa mencatat riwayat.
                                                    Terbitkan &amp; Unduh Word mencatat dokumen ke riwayat lalu
                                                    mengunduh file .docx.
                                                </p>
                                            ) : null}
                                        </div>
                                    </form>

                                    <section
                                        aria-label="Pratinjau dokumen"
                                        className="flex min-w-0 flex-col gap-3 rounded-2xl border border-line bg-white p-4 shadow-[0_1px_2px_rgba(38,51,42,0.04)] sm:p-5 xl:sticky xl:top-0"
                                    >
                                        <div className="flex flex-wrap items-start justify-between gap-2">
                                            <div>
                                                <h3 className="font-display text-base font-bold text-ink">Pratinjau</h3>
                                                <p className="mt-0.5 text-xs text-muted">
                                                    {previewResponse
                                                        ? previewStale
                                                            ? 'Klik Pratinjau untuk memperbarui tampilan.'
                                                            : format === 'docx'
                                                              ? 'Tampilan cetak terakhir (mode Word tidak memperbaruinya).'
                                                              : 'Tampilan cetak terakhir.'
                                                        : format === 'docx'
                                                          ? 'Mode Word: berkas .docx diunduh lewat tombol Pratinjau Word.'
                                                          : 'Belum ada pratinjau.'}
                                                </p>
                                            </div>
                                            <div className="flex flex-wrap items-center gap-2">
                                                {format === 'print' ? (
                                                    <>
                                                        {previewStale && previewResponse ? (
                                                            <Badge tone="warning">Pratinjau perlu diperbarui</Badge>
                                                        ) : null}
                                                        <Button
                                                            type="button"
                                                            variant="secondary"
                                                            size="sm"
                                                            onClick={handlePrint}
                                                            disabled={!previewResponse}
                                                        >
                                                            Cetak
                                                        </Button>
                                                    </>
                                                ) : null}
                                            </div>
                                        </div>

                                        {printError ? (
                                            <div
                                                role="alert"
                                                className="rounded-xl border border-rose-200 bg-rose-50 px-3 py-2.5 text-xs text-rose-800"
                                            >
                                                {printError}
                                            </div>
                                        ) : null}

                                        {previewResponse ? (
                                            <DocumentPaperPreview response={previewResponse} />
                                        ) : (
                                            <div className="flex min-h-48 flex-col items-center justify-center gap-1 rounded-xl border border-dashed border-line bg-canvas/50 px-4 py-8 text-center text-xs text-muted">
                                                <p className="font-medium text-ink/75">
                                                    {format === 'docx' ? 'Pratinjau Word' : 'Belum ada pratinjau'}
                                                </p>
                                                <p>
                                                    {format === 'docx'
                                                        ? 'Klik Pratinjau Word untuk mengunduh berkas .docx. Pratinjau kertas tidak berubah dalam mode Word.'
                                                        : 'Isi form lalu klik Pratinjau untuk melihat tampilan dokumen.'}
                                                </p>
                                            </div>
                                        )}
                                    </section>
                                </div>
                            ) : null}

                            <section aria-label="Riwayat dokumen terbit" className={documentCardClasses}>
                                <div className="mb-4 flex flex-wrap items-start justify-between gap-2">
                                    <div>
                                        <h3 className="font-display text-base font-bold text-ink">
                                            Riwayat dokumen terbit
                                        </h3>
                                        <p className="mt-1 text-xs text-muted">
                                            Dokumen yang sudah diterbitkan untuk submisi ini.
                                        </p>
                                    </div>
                                    <span className="text-xs text-muted">{history.length} dokumen</span>
                                </div>

                                {history.length === 0 ? (
                                    <EmptyState
                                        title="Belum ada dokumen diterbitkan."
                                        description="Dokumen yang diterbitkan untuk submisi ini akan tercatat di sini."
                                    />
                                ) : (
                                    <ul className="flex flex-col gap-2.5">
                                        {history.map((document) => (
                                            <li
                                                key={document.id}
                                                className="rounded-xl border border-line bg-canvas/40 px-3 py-3"
                                            >
                                                <div className="flex flex-wrap items-start justify-between gap-2">
                                                    <div className="min-w-0">
                                                        <p className="text-sm font-semibold break-words text-ink">
                                                            {document.template_name.trim() || 'Template'}
                                                        </p>
                                                        <p className="mt-0.5 font-mono text-xs font-semibold break-all text-primary">
                                                            {document.letter_number.trim() || '—'}
                                                        </p>
                                                    </div>
                                                    <div className="flex shrink-0 flex-wrap items-center gap-1.5">
                                                        <Badge tone="info">{issueFormatLabel(document.format)}</Badge>
                                                    </div>
                                                </div>

                                                <dl className="mt-2.5 grid grid-cols-2 gap-x-3 gap-y-2 text-xs">
                                                    <div>
                                                        <dt className="text-[11px] font-semibold tracking-wide text-muted uppercase">
                                                            Tanggal surat
                                                        </dt>
                                                        <dd className="mt-0.5 break-words text-ink/85">
                                                            {document.letter_date.trim() || '—'}
                                                        </dd>
                                                    </div>
                                                    <div>
                                                        <dt className="text-[11px] font-semibold tracking-wide text-muted uppercase">
                                                            Kota
                                                        </dt>
                                                        <dd className="mt-0.5 break-words text-ink/85">
                                                            {document.issue_city.trim() || '—'}
                                                        </dd>
                                                    </div>
                                                    <div>
                                                        <dt className="text-[11px] font-semibold tracking-wide text-muted uppercase">
                                                            Penanda tangan
                                                        </dt>
                                                        <dd className="mt-0.5 break-words text-ink/85">
                                                            {document.signer_name.trim() || '—'}
                                                            {document.signer_title.trim() !== ''
                                                                ? ` · ${document.signer_title.trim()}`
                                                                : ''}
                                                            {document.signer_nip.trim() !== ''
                                                                ? ` · NIP ${document.signer_nip.trim()}`
                                                                : ''}
                                                        </dd>
                                                    </div>
                                                    <div>
                                                        <dt className="text-[11px] font-semibold tracking-wide text-muted uppercase">
                                                            Diterbitkan oleh
                                                        </dt>
                                                        <dd className="mt-0.5 break-words text-ink/85">
                                                            {document.issued_by_name.trim() || '—'}
                                                        </dd>
                                                    </div>
                                                    <div className="col-span-2">
                                                        <dt className="text-[11px] font-semibold tracking-wide text-muted uppercase">
                                                            Waktu terbit
                                                        </dt>
                                                        <dd className="mt-0.5 text-ink/85">
                                                            <time
                                                                dateTime={document.issued_at}
                                                                title={document.issued_at}
                                                            >
                                                                {formatDate(document.issued_at) || '—'}
                                                            </time>
                                                        </dd>
                                                    </div>
                                                </dl>
                                            </li>
                                        ))}
                                    </ul>
                                )}
                            </section>
                        </div>
                    ) : null}
                </div>
            </div>
        </div>
    );
}
