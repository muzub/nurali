import { Head } from '@inertiajs/react';
import { useEffect, useState, type FormEvent } from 'react';

import HtmlSandbox, { type HtmlSandboxSubmitResult } from '../../components/pages/HtmlSandbox';
import PublicFormField from '../../components/pages/PublicFormField';
import PublicLookupControl from '../../components/pages/PublicLookupControl';
import PublicVerifyPanel from '../../components/pages/PublicVerifyPanel';
import Button, { buttonClasses } from '../../components/ui/Button';
import { formatDate } from '../../lib/format';
import { createBridgeToken, type SandboxValues } from '../../lib/htmlSandbox';
import {
    VISITOR_SESSION_EXPIRED_MESSAGE,
    VISITOR_SIGN_IN_REQUIRED_CODE,
    buildInitialAnswers,
    buildPublicAnswersPayload,
    createIdempotencyKey,
    isPublicLookupField,
    parseApiError,
    parsePublicPage,
    parseSubmitResponse,
    parseUnlockResponse,
    validatePublicAnswers,
    visitorSignInErrorMessage,
    type ParsedApiError,
    type PublicAnswerValue,
    type PublicAnswers,
    type PublicReceipt,
} from '../../schemas/publicPage';
import type { PageField, PublicPage } from '../../types';

interface PublicPageProps {
    slug: string;
}

const inputClasses = 'input-field h-11';

async function readJson(response: Response): Promise<unknown> {
    try {
        return (await response.json()) as unknown;
    } catch {
        return null;
    }
}

function mapUnlockError(status: number, err: ParsedApiError): string {
    if (err.code === VISITOR_SIGN_IN_REQUIRED_CODE) {
        return VISITOR_SESSION_EXPIRED_MESSAGE;
    }

    if (err.code === 'INVALID_PASSWORD') {
        return 'Password salah. Silakan coba lagi.';
    }

    if (status === 429) {
        return 'Terlalu banyak percobaan. Tunggu beberapa saat lalu coba lagi.';
    }

    if (err.code === 'SCHEDULE_CLOSED') {
        return 'Formulir belum dibuka atau sudah berada di luar jadwal yang ditentukan.';
    }

    if (err.code === 'FORM_CLOSED') {
        return 'Formulir sudah ditutup.';
    }

    if (err.code === 'PAGE_LOCKED') {
        return 'Halaman ini masih terkunci. Periksa password Anda.';
    }

    return err.message.trim() || 'Gagal membuka halaman. Coba lagi beberapa saat lagi.';
}

function fieldErrorFor(field: PageField, errors: Record<string, string>): string | undefined {
    const keys = [field.id, `answers.${field.id}`, `answers[${field.id}]`, `fields.${field.id}`, field.label];

    for (const key of keys) {
        if (key !== '' && typeof errors[key] === 'string' && errors[key] !== '') {
            return errors[key];
        }
    }

    return undefined;
}

export default function Public({ slug }: PublicPageProps) {
    const [loading, setLoading] = useState(true);
    const [unavailable, setUnavailable] = useState<string | null>(null);
    const [page, setPage] = useState<PublicPage | null>(null);
    const [unlockToken, setUnlockToken] = useState<string | null>(null);
    const [password, setPassword] = useState('');
    const [unlocking, setUnlocking] = useState(false);
    const [gateError, setGateError] = useState<string | null>(null);
    const [answers, setAnswers] = useState<PublicAnswers>({});
    const [fieldErrors, setFieldErrors] = useState<Record<string, string>>({});
    const [formError, setFormError] = useState<string | null>(null);
    const [reloadRequired, setReloadRequired] = useState(false);
    const [submitting, setSubmitting] = useState(false);
    const [submitted, setSubmitted] = useState<PublicReceipt | null>(null);
    const [idempotencyKey, setIdempotencyKey] = useState('');
    const [visitorError, setVisitorError] = useState<string | null>(null);
    const [reloadKey, setReloadKey] = useState(0);
    const [bridgeToken, setBridgeToken] = useState(() => createBridgeToken());

    useEffect(() => {
        if (typeof window === 'undefined') {
            return;
        }

        const params = new URLSearchParams(window.location.search);

        setVisitorError(visitorSignInErrorMessage(params.get('visitor_error')));

        if (params.has('visitor_error')) {
            params.delete('visitor_error');
            const query = params.toString();
            const nextUrl = `${window.location.pathname}${query !== '' ? `?${query}` : ''}${window.location.hash}`;

            window.history.replaceState(window.history.state, '', nextUrl);
        }
    }, [slug]);

    useEffect(() => {
        let cancelled = false;

        setLoading(true);
        setUnavailable(null);
        setPage(null);
        setUnlockToken(null);
        setPassword('');
        setGateError(null);
        setAnswers({});
        setFieldErrors({});
        setFormError(null);
        setReloadRequired(false);
        setSubmitting(false);
        setSubmitted(null);
        setIdempotencyKey('');

        async function load() {
            try {
                const response = await fetch(`/api/v1/public/pages/${encodeURIComponent(slug)}`, {
                    method: 'GET',
                    headers: { Accept: 'application/json' },
                    credentials: 'same-origin',
                    cache: 'no-store',
                });
                const body = await readJson(response);

                if (cancelled) {
                    return;
                }

                if (response.status === 404) {
                    setUnavailable('Halaman tidak ditemukan atau belum dipublikasikan.');
                    return;
                }

                if (response.status === 403) {
                    const err = parseApiError(body);
                    setUnavailable(
                        err.code === VISITOR_SIGN_IN_REQUIRED_CODE
                            ? 'Masuk dengan Google diperlukan untuk membuka halaman ini. Muat ulang halaman setelah masuk.'
                            : err.message.trim() || 'Halaman ini tidak tersedia untuk umum.',
                    );
                    return;
                }

                if (!response.ok) {
                    const err = parseApiError(body);
                    setUnavailable(err.message.trim() || 'Gagal memuat halaman. Coba lagi beberapa saat lagi.');
                    return;
                }

                const parsed = parsePublicPage(body);

                if (!parsed) {
                    setUnavailable('Data halaman tidak valid atau tidak tersedia.');
                    return;
                }

                setPage(parsed);
                setBridgeToken(createBridgeToken());

                if (!parsed.locked) {
                    setAnswers(buildInitialAnswers(parsed.fields ?? []));
                    setIdempotencyKey(createIdempotencyKey());
                }
            } catch {
                if (!cancelled) {
                    setUnavailable('Tidak dapat terhubung ke server. Periksa koneksi lalu muat ulang halaman.');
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
    }, [slug, reloadKey]);

    async function unlockPage() {
        if (unlocking) {
            return;
        }

        if (password.trim() === '') {
            setGateError('Password wajib diisi.');
            return;
        }

        setUnlocking(true);
        setGateError(null);

        try {
            const response = await fetch(`/api/v1/public/pages/${encodeURIComponent(slug)}/unlock`, {
                method: 'POST',
                headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
                credentials: 'same-origin',
                body: JSON.stringify({ password }),
            });
            const body = await readJson(response);

            if (response.ok) {
                const parsed = parseUnlockResponse(body);

                if (!parsed) {
                    setGateError('Respons server tidak valid. Coba lagi beberapa saat lagi.');
                    return;
                }

                setPage(parsed.page);
                setUnlockToken(parsed.unlock_token);
                setBridgeToken(createBridgeToken());
                setPassword('');
                setGateError(null);
                setAnswers(buildInitialAnswers(parsed.page.fields ?? []));
                setFieldErrors({});
                setFormError(null);
                setReloadRequired(false);
                setSubmitted(null);
                setIdempotencyKey(createIdempotencyKey());
                return;
            }

            const err = parseApiError(body);

            if (err.code === VISITOR_SIGN_IN_REQUIRED_CODE) {
                setGateError(null);
                setVisitorError(VISITOR_SESSION_EXPIRED_MESSAGE);
                setReloadKey((current) => current + 1);
                return;
            }

            setGateError(mapUnlockError(response.status, err));
        } catch {
            setGateError('Tidak dapat terhubung ke server. Periksa koneksi lalu coba lagi.');
        } finally {
            setUnlocking(false);
        }
    }

    function handleUnlockSubmit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        void unlockPage();
    }

    function handleAnswerChange(fieldId: string, value: PublicAnswerValue) {
        setAnswers((previous) => ({ ...previous, [fieldId]: value }));
        setFieldErrors((previous) => {
            const keys = [fieldId, `answers.${fieldId}`, `answers[${fieldId}]`, `fields.${fieldId}`];
            const hasError = keys.some((key) => typeof previous[key] === 'string' && previous[key] !== '');

            if (!hasError) {
                return previous;
            }

            const next: Record<string, string> = {};

            for (const [key, message] of Object.entries(previous)) {
                if (!keys.includes(key)) {
                    next[key] = message;
                }
            }

            return next;
        });

        if (!reloadRequired) {
            setFormError(null);
        }
    }

    function applyLookupValues(values: Record<string, string>) {
        const allowed = new Set((page?.fields ?? []).map((field) => field.id));

        setAnswers((previous) => {
            const next = { ...previous };

            for (const [fieldId, value] of Object.entries(values)) {
                if (allowed.has(fieldId)) {
                    next[fieldId] = value;
                }
            }

            return next;
        });
        setFieldErrors((previous) => {
            const next: Record<string, string> = {};

            for (const [key, value] of Object.entries(previous)) {
                if (!allowed.has(key)) {
                    next[key] = value;
                }
            }

            return next;
        });
    }

    async function submitAnswers(fields: PageField[], currentPage: PublicPage) {
        if (submitting) {
            return;
        }

        const key = idempotencyKey || createIdempotencyKey();

        if (idempotencyKey === '') {
            setIdempotencyKey(key);
        }

        setSubmitting(true);
        setFormError(null);
        setReloadRequired(false);

        try {
            const response = await fetch(`/api/v1/public/pages/${encodeURIComponent(slug)}/submit`, {
                method: 'POST',
                headers: {
                    'Content-Type': 'application/json',
                    Accept: 'application/json',
                    'Idempotency-Key': key,
                },
                credentials: 'same-origin',
                body: JSON.stringify({
                    expected_version: currentPage.version,
                    answers: buildPublicAnswersPayload(fields, answers),
                    ...(unlockToken ? { unlock_token: unlockToken } : {}),
                }),
            });
            const body = await readJson(response);

            if (response.ok) {
                const receipt = parseSubmitResponse(body);

                if (!receipt) {
                    setFormError('Respons server tidak valid. Coba kirim ulang beberapa saat lagi.');
                    return;
                }

                setSubmitted(receipt);
                setFieldErrors({});
                setFormError(null);
                setReloadRequired(false);
                return;
            }

            const err = parseApiError(body);

            if (err.code === VISITOR_SIGN_IN_REQUIRED_CODE) {
                setVisitorError(VISITOR_SESSION_EXPIRED_MESSAGE);
                setReloadKey((current) => current + 1);
                return;
            }

            if (response.status === 422 && err.code === 'VALIDATION_FAILED') {
                setFieldErrors(err.field_errors);
                setFormError(
                    Object.keys(err.field_errors).length > 0
                        ? 'Periksa kembali jawaban yang ditandai.'
                        : err.message.trim() || 'Periksa kembali jawaban Anda.',
                );
                return;
            }

            if (response.status === 409) {
                if (err.code === 'UNIQUE_KEY_DUPLICATE') {
                    setFormError('Jawaban dengan nilai unik tersebut sudah pernah dikirim. Gunakan nilai lain.');
                } else if (err.code === 'SUBMISSION_CONFLICT') {
                    setFormError('Formulir telah diperbarui. Muat ulang halaman untuk mengisi versi terbaru.');
                    setReloadRequired(true);
                } else if (err.code === 'IDEMPOTENCY_CONFLICT') {
                    setFormError('Permintaan ini sudah pernah diproses dengan data berbeda. Muat ulang halaman.');
                    setReloadRequired(true);
                } else {
                    setFormError(err.message.trim() || 'Terjadi konflik saat mengirim jawaban.');
                }

                return;
            }

            if (response.status === 403) {
                if (err.code === 'FORM_CLOSED') {
                    setFormError('Formulir sudah ditutup dan tidak menerima jawaban baru.');
                } else if (err.code === 'SCHEDULE_CLOSED') {
                    setFormError('Formulir sedang berada di luar jadwal pengisian.');
                } else if (err.code === 'PAGE_LOCKED') {
                    setFormError('Halaman ini memerlukan password. Muat ulang halaman lalu buka kembali.');
                } else {
                    setFormError(err.message.trim() || 'Anda tidak diizinkan mengirim formulir ini.');
                }

                return;
            }

            if (response.status === 429) {
                setFormError('Terlalu banyak percobaan. Tunggu beberapa saat lalu coba lagi.');
                return;
            }

            setFormError(err.message.trim() || 'Gagal mengirim jawaban. Coba lagi beberapa saat lagi.');
        } catch {
            setFormError('Tidak dapat terhubung ke server. Periksa koneksi lalu coba kirim ulang.');
        } finally {
            setSubmitting(false);
        }
    }

    async function submitHtmlAnswers(values: SandboxValues, requestId: string): Promise<HtmlSandboxSubmitResult> {
        if (!page || !page.html) {
            return { success: false, message: 'Formulir HTML tidak tersedia.' };
        }

        try {
            const checkResponse = await fetch(`/api/v1/public/pages/${encodeURIComponent(slug)}`, {
                method: 'GET',
                headers: { Accept: 'application/json' },
                credentials: 'same-origin',
                cache: 'no-store',
            });
            const checkBody = await readJson(checkResponse);
            if (!checkResponse.ok) {
                const err = parseApiError(checkBody);
                return {
                    success: false,
                    message: err.message.trim() || 'Formulir HTML tidak dapat diperiksa. Coba lagi.',
                };
            }
            const current = parsePublicPage(checkBody);
            if (!current || !current.html) {
                return { success: false, message: 'Formulir HTML sudah tidak tersedia.' };
            }
            if (!current.html.collect || !current.settings.collect_responses) {
                return { success: false, message: 'Pengumpulan jawaban HTML sudah ditutup.' };
            }
            if (current.version !== page.version || current.html.source !== page.html.source) {
                return { success: false, message: 'Halaman HTML telah berubah. Muat ulang halaman untuk melanjutkan.' };
            }
        } catch {
            return { success: false, message: 'Tidak dapat memeriksa status formulir. Coba lagi.' };
        }

        try {
            const response = await fetch(`/api/v1/public/pages/${encodeURIComponent(slug)}/submit`, {
                method: 'POST',
                headers: {
                    'Content-Type': 'application/json',
                    Accept: 'application/json',
                    'Idempotency-Key': requestId,
                },
                credentials: 'same-origin',
                body: JSON.stringify({
                    expected_version: page.version,
                    answers: values,
                    ...(unlockToken ? { unlock_token: unlockToken } : {}),
                }),
            });
            const body = await readJson(response);
            if (response.ok) {
                const receipt = parseSubmitResponse(body);
                if (!receipt) {
                    return {
                        success: false,
                        message: 'Respons server tidak valid. Coba kirim ulang beberapa saat lagi.',
                    };
                }
                return { success: true, message: 'Jawaban berhasil dikirim.', receipt };
            }
            const err = parseApiError(body);
            if (err.code === VISITOR_SIGN_IN_REQUIRED_CODE) {
                setVisitorError(VISITOR_SESSION_EXPIRED_MESSAGE);
                setReloadKey((current) => current + 1);
                return { success: false, message: VISITOR_SESSION_EXPIRED_MESSAGE };
            }
            if (response.status === 422 && err.code === 'VALIDATION_FAILED') {
                return {
                    success: false,
                    message:
                        Object.keys(err.field_errors).length > 0
                            ? 'Lengkapi jawaban wajib pada formulir HTML.'
                            : err.message.trim() || 'Periksa kembali jawaban Anda.',
                };
            }
            if (response.status === 409) {
                if (err.code === 'SUBMISSION_CONFLICT') {
                    return {
                        success: false,
                        message: 'Formulir telah diperbarui. Muat ulang halaman untuk mengisi versi terbaru.',
                    };
                }
                return { success: false, message: err.message.trim() || 'Terjadi konflik saat mengirim jawaban.' };
            }
            if (response.status === 403) {
                if (err.code === 'FORM_CLOSED') {
                    return { success: false, message: 'Formulir sudah ditutup dan tidak menerima jawaban baru.' };
                }
                if (err.code === 'SCHEDULE_CLOSED') {
                    return { success: false, message: 'Formulir sedang berada di luar jadwal pengisian.' };
                }
                if (err.code === 'PAGE_LOCKED') {
                    return {
                        success: false,
                        message: 'Halaman ini memerlukan password. Muat ulang halaman lalu buka kembali.',
                    };
                }
                return { success: false, message: err.message.trim() || 'Anda tidak diizinkan mengirim formulir ini.' };
            }
            if (response.status === 429) {
                return { success: false, message: 'Terlalu banyak percobaan. Tunggu beberapa saat lalu coba lagi.' };
            }
            return {
                success: false,
                message: err.message.trim() || 'Gagal mengirim jawaban. Coba lagi beberapa saat lagi.',
            };
        } catch {
            return {
                success: false,
                message: 'Tidak dapat terhubung ke server. Periksa koneksi lalu coba kirim ulang.',
            };
        }
    }

    function handleSubmit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();

        if (!page || submitting) {
            return;
        }

        const fields = page.fields ?? [];
        const nextErrors = validatePublicAnswers(fields, answers);
        setFieldErrors(nextErrors);

        if (Object.keys(nextErrors).length > 0) {
            setFormError('Periksa kembali jawaban yang ditandai.');
            return;
        }

        void submitAnswers(fields, page);
    }

    function handleReset() {
        if (!page) {
            return;
        }

        setSubmitted(null);
        setAnswers(buildInitialAnswers(page.fields ?? []));
        setFieldErrors({});
        setFormError(null);
        setReloadRequired(false);
        setIdempotencyKey(createIdempotencyKey());
        setBridgeToken(createBridgeToken());
    }

    function reloadPage() {
        if (typeof window !== 'undefined') {
            window.location.reload();
        }
    }

    const title = page?.title.trim() || 'Formulir';
    const accent = page && /^#[0-9a-fA-F]{6}$/.test(page.color) ? page.color : '#003366';
    const fields = page?.fields ?? [];
    const html = page?.html ?? null;
    const htmlCollectActive = Boolean(html && html.collect && page?.settings.collect_responses);
    const htmlFrameUrl = html
        ? `/api/v1/public/pages/${encodeURIComponent(slug)}/html?bridge_token=${encodeURIComponent(bridgeToken)}&v=${page?.version ?? 1}${
              unlockToken ? `&unlock_token=${encodeURIComponent(unlockToken)}` : ''
          }`
        : '';
    const htmlStorageKey = html ? `nuralink:html-draft:${slug}:${page?.version ?? 1}:${html.file_name}` : null;
    const locked = Boolean(page && page.locked && !unlockToken);
    const visitorGate = Boolean(page && page.require_ui_sign_in && !page.visitor_signed_in);
    const visitorEmail =
        page?.visitor_signed_in === true && typeof page.visitor_email === 'string' ? page.visitor_email.trim() : '';
    const visitorSignInConfigured = page?.visitor_sign_in_configured !== false;
    const visitorSignInHref = `/auth/google/visitor/redirect?slug=${encodeURIComponent(slug)}&next=${encodeURIComponent(`/p/${slug}`)}`;

    return (
        <>
            <Head title={page ? `${title} · Nuralink` : 'Nuralink'} />

            <div className="relative min-h-screen overflow-hidden bg-canvas font-sans text-ink">
                <div className="relative h-1 w-full" style={{ backgroundColor: accent }} aria-hidden="true" />
                <main className="relative mx-auto flex w-full max-w-2xl flex-col gap-5 px-4 py-8 sm:px-6 sm:py-12">
                    {loading ? (
                        <section role="status" className="card-surface p-8 text-center">
                            <p className="text-sm text-muted">Memuat formulir…</p>
                        </section>
                    ) : null}

                    {!loading && unavailable ? (
                        <section className="flex flex-col items-center gap-2 card-surface p-8 text-center">
                            <h1 className="font-display text-[22px] leading-tight font-semibold tracking-[-0.02em] text-ink">
                                Halaman tidak tersedia
                            </h1>
                            <p className="max-w-md text-[15px] leading-relaxed text-muted">{unavailable}</p>
                        </section>
                    ) : null}

                    {!loading && !unavailable && page ? (
                        <>
                            {visitorEmail !== '' ? (
                                <div className="flex justify-end">
                                    <span
                                        title={`Masuk sebagai ${visitorEmail}`}
                                        className="inline-flex max-w-full min-w-0 items-center gap-1.5 rounded-[var(--r-sm)] border border-[color-mix(in_srgb,var(--success)_26%,var(--border))] bg-[color-mix(in_srgb,var(--success)_10%,var(--surface))] px-3 py-1.5 text-xs font-medium text-[var(--success-ink)]"
                                    >
                                        <svg
                                            viewBox="0 0 24 24"
                                            fill="none"
                                            stroke="currentColor"
                                            strokeWidth="2.2"
                                            className="h-3.5 w-3.5 shrink-0"
                                            aria-hidden="true"
                                        >
                                            <path
                                                d="m5 12.5 4.2 4.2L19 7"
                                                strokeLinecap="round"
                                                strokeLinejoin="round"
                                            />
                                        </svg>
                                        <span className="truncate">Masuk sebagai {visitorEmail}</span>
                                    </span>
                                </div>
                            ) : null}

                            {!submitted ? (
                                <header className="flex flex-col gap-2 card-surface p-6 sm:p-8">
                                    <h1 className="font-display text-[28px] leading-tight font-semibold tracking-[-0.03em] break-words text-ink sm:text-[34px]">
                                        {title}
                                    </h1>
                                    {page.description.trim() !== '' ? (
                                        <p className="text-sm leading-relaxed break-words whitespace-pre-wrap text-muted">
                                            {page.description}
                                        </p>
                                    ) : null}
                                </header>
                            ) : null}

                            {visitorGate ? (
                                <div className="flex flex-col gap-3">
                                    {visitorError ? (
                                        <div role="alert" className="alert alert-danger">
                                            {visitorError}
                                        </div>
                                    ) : null}

                                    <section
                                        aria-labelledby="public-visitor-gate-heading"
                                        className="flex flex-col gap-5 card-surface p-6 sm:p-8"
                                    >
                                        <div className="flex items-start gap-3">
                                            <span
                                                className="flex h-12 w-12 shrink-0 items-center justify-center rounded-[var(--r-md)] border border-[var(--border)] bg-[var(--surface)]"
                                                aria-hidden="true"
                                            >
                                                <GoogleGlyph className="h-6 w-6" />
                                            </span>
                                            <div className="min-w-0">
                                                <h2
                                                    id="public-visitor-gate-heading"
                                                    className="font-display text-[20px] leading-tight font-semibold tracking-[-0.02em] text-ink sm:text-[22px]"
                                                >
                                                    Masuk dengan Google diperlukan
                                                </h2>
                                                <p className="mt-1 text-sm leading-relaxed text-muted">
                                                    Formulir ini hanya dapat diakses dengan akun Google yang diizinkan
                                                    workspace. Masuk untuk melihat dan mengisi formulir.
                                                </p>
                                            </div>
                                        </div>

                                        {!visitorSignInConfigured ? (
                                            <div
                                                id="public-visitor-gate-warning"
                                                className="flex items-start gap-2.5 alert alert-warning"
                                            >
                                                <svg
                                                    viewBox="0 0 24 24"
                                                    fill="none"
                                                    stroke="currentColor"
                                                    strokeWidth="1.8"
                                                    strokeLinecap="round"
                                                    strokeLinejoin="round"
                                                    className="mt-0.5 h-4 w-4 shrink-0"
                                                    aria-hidden="true"
                                                >
                                                    <path d="M12 4.5 3.8 18.2a1 1 0 0 0 .86 1.5h14.68a1 1 0 0 0 .86-1.5L12 4.5Z" />
                                                    <path d="M12 9.5v4.2M12 16.6v.3" />
                                                </svg>
                                                <p>
                                                    Login Google belum dikonfigurasi untuk workspace ini. Hubungi admin.
                                                </p>
                                            </div>
                                        ) : null}

                                        <div>
                                            {visitorSignInConfigured ? (
                                                <a
                                                    href={visitorSignInHref}
                                                    className={buttonClasses('primary', 'md', 'h-12 w-full sm:w-auto')}
                                                >
                                                    Masuk dengan Google
                                                </a>
                                            ) : (
                                                <button
                                                    type="button"
                                                    disabled
                                                    aria-describedby="public-visitor-gate-warning"
                                                    className={buttonClasses('primary', 'md', 'h-12 w-full sm:w-auto')}
                                                >
                                                    Masuk dengan Google
                                                </button>
                                            )}
                                        </div>
                                    </section>
                                </div>
                            ) : locked ? (
                                <section
                                    aria-label="Halaman dilindungi password"
                                    className="flex flex-col gap-4 card-surface p-6 sm:p-8"
                                >
                                    <div className="flex items-start gap-3">
                                        <span
                                            className="flex h-11 w-11 shrink-0 items-center justify-center rounded-[var(--r-md)] border border-primary/20 bg-primary/10 text-primary"
                                            aria-hidden="true"
                                        >
                                            <svg
                                                viewBox="0 0 24 24"
                                                fill="none"
                                                stroke="currentColor"
                                                strokeWidth="1.8"
                                                className="h-5 w-5"
                                            >
                                                <rect x="5" y="10.5" width="14" height="9.5" rx="2" />
                                                <path d="M8.5 10.5V7.8a3.5 3.5 0 0 1 7 0v2.7" />
                                            </svg>
                                        </span>
                                        <div className="min-w-0">
                                            <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                                                Halaman ini dilindungi
                                            </h2>
                                            <p className="mt-1 text-sm leading-relaxed text-muted">
                                                Masukkan password untuk membuka dan mengisi formulir.
                                            </p>
                                        </div>
                                    </div>

                                    <form onSubmit={handleUnlockSubmit} noValidate className="flex flex-col gap-4">
                                        <div className="flex flex-col">
                                            <label htmlFor="public-page-password" className="field-label">
                                                Password
                                            </label>
                                            <input
                                                id="public-page-password"
                                                type="password"
                                                value={password}
                                                onChange={(event) => setPassword(event.target.value)}
                                                placeholder="Masukkan password"
                                                autoComplete="current-password"
                                                disabled={unlocking}
                                                aria-invalid={gateError ? true : undefined}
                                                aria-describedby={gateError ? 'public-page-password-error' : undefined}
                                                className={inputClasses}
                                            />
                                            {gateError ? (
                                                <p
                                                    id="public-page-password-error"
                                                    role="alert"
                                                    className="text-[13px] text-rose-700"
                                                >
                                                    {gateError}
                                                </p>
                                            ) : null}
                                        </div>
                                        <div>
                                            <Button type="submit" disabled={unlocking}>
                                                {unlocking ? 'Membuka…' : 'Buka'}
                                            </Button>
                                        </div>
                                    </form>
                                </section>
                            ) : submitted ? (
                                <section
                                    aria-label="Bukti pengiriman"
                                    className="flex flex-col items-center gap-4 card-surface p-6 text-center sm:p-8"
                                >
                                    <span
                                        className="flex h-12 w-12 items-center justify-center rounded-[var(--r-md)] border border-[color-mix(in_srgb,var(--success)_26%,var(--border))] bg-[color-mix(in_srgb,var(--success)_10%,var(--surface))] text-[var(--success-ink)]"
                                        aria-hidden="true"
                                    >
                                        <svg
                                            viewBox="0 0 24 24"
                                            fill="none"
                                            stroke="currentColor"
                                            strokeWidth="2.2"
                                            className="h-6 w-6"
                                        >
                                            <path
                                                d="m5 12.5 4.2 4.2L19 7"
                                                strokeLinecap="round"
                                                strokeLinejoin="round"
                                            />
                                        </svg>
                                    </span>
                                    <div>
                                        <h2 className="font-display text-[22px] leading-tight font-semibold tracking-[-0.02em] text-ink">
                                            Jawaban terkirim
                                        </h2>
                                        <p className="mt-1 text-sm leading-relaxed text-muted">
                                            Terima kasih. Simpan nomor receipt berikut sebagai bukti pengiriman.
                                        </p>
                                    </div>

                                    <dl className="flex w-full max-w-md flex-col surface-inset px-4 py-2 text-left text-sm">
                                        <div className="flex flex-col gap-0.5 border-b border-black/8 py-2">
                                            <dt className="text-xs font-medium text-muted">Nomor receipt</dt>
                                            <dd className="font-mono text-base font-semibold break-all text-ink">
                                                {submitted.receipt_number}
                                            </dd>
                                        </div>
                                        <div className="flex items-center justify-between gap-3 border-b border-black/8 py-2">
                                            <dt className="text-xs font-medium text-muted">Status</dt>
                                            <dd className="text-right font-medium text-ink">
                                                {submitted.status_label || submitted.status || 'Terkirim'}
                                            </dd>
                                        </div>
                                        <div className="flex items-center justify-between gap-3 py-2">
                                            <dt className="text-xs font-medium text-muted">Waktu</dt>
                                            <dd className="text-right text-ink">
                                                <time dateTime={submitted.submitted_at}>
                                                    {formatDate(submitted.submitted_at) ||
                                                        submitted.submitted_at ||
                                                        '—'}
                                                </time>
                                            </dd>
                                        </div>
                                        {submitted.ticket_token ? (
                                            <div className="flex flex-col gap-0.5 border-t border-black/8 py-2">
                                                <dt className="text-xs font-medium text-muted">Token tiket</dt>
                                                <dd className="font-mono text-xs font-semibold break-all text-ink">
                                                    {submitted.ticket_token}
                                                </dd>
                                            </div>
                                        ) : null}
                                    </dl>

                                    {submitted.tracking_token ? (
                                        <a
                                            href={`/track/${encodeURIComponent(slug)}/${encodeURIComponent(submitted.tracking_token)}`}
                                            className={buttonClasses('secondary', 'sm')}
                                        >
                                            Lacak permintaan
                                        </a>
                                    ) : null}
                                    <Button type="button" variant="secondary" onClick={handleReset}>
                                        Isi lagi
                                    </Button>
                                </section>
                            ) : html ? (
                                <section className="flex flex-col gap-4 card-surface p-5 sm:p-6">
                                    <div className="flex flex-wrap items-start justify-between gap-2">
                                        <div className="min-w-0">
                                            <h2 className="font-display text-lg leading-snug font-semibold tracking-[-0.01em] text-ink">
                                                {htmlCollectActive ? 'Formulir HTML' : 'Pratinjau halaman HTML'}
                                            </h2>
                                            <p className="mt-1 text-xs leading-relaxed text-muted">
                                                {htmlCollectActive
                                                    ? 'Isi formulir di bawah ini lalu kirim. Jawaban tersimpan sebagai respons halaman.'
                                                    : 'Pengumpulan jawaban untuk halaman HTML ini belum diaktifkan.'}
                                            </p>
                                        </div>
                                        <span className="font-mono text-xs break-all text-muted">{html.file_name}</span>
                                    </div>
                                    <HtmlSandbox
                                        key={`${bridgeToken}-${page?.version ?? 0}`}
                                        frameUrl={htmlFrameUrl}
                                        token={bridgeToken}
                                        fields={html.fields}
                                        preview={!htmlCollectActive}
                                        autosave={htmlCollectActive}
                                        storageKey={htmlCollectActive ? htmlStorageKey : null}
                                        onSubmit={htmlCollectActive ? submitHtmlAnswers : undefined}
                                        onSuccess={(result) => {
                                            if (result.receipt) {
                                                setSubmitted(result.receipt);
                                                setFieldErrors({});
                                                setFormError(null);
                                                setReloadRequired(false);
                                            }
                                        }}
                                    />
                                </section>
                            ) : (
                                <form
                                    onSubmit={handleSubmit}
                                    noValidate
                                    className="flex flex-col gap-5 card-surface p-6 sm:p-8"
                                >
                                    {fields.length === 0 ? (
                                        <p className="surface-inset border-dashed px-4 py-6 text-center text-sm text-muted">
                                            Formulir ini belum memiliki pertanyaan.
                                        </p>
                                    ) : (
                                        fields.map((field) => {
                                            const answer = answers[field.id];
                                            const lookupKey = typeof answer === 'string' ? answer : '';

                                            return (
                                                <div key={field.id} className="flex flex-col gap-2.5">
                                                    <PublicFormField
                                                        field={field}
                                                        value={answer}
                                                        error={fieldErrorFor(field, fieldErrors)}
                                                        disabled={submitting}
                                                        slug={slug}
                                                        onChange={(value) => handleAnswerChange(field.id, value)}
                                                    />
                                                    {isPublicLookupField(field) ? (
                                                        <PublicLookupControl
                                                            slug={slug}
                                                            field={field}
                                                            lookupKey={lookupKey}
                                                            disabled={submitting}
                                                            onApplyValues={applyLookupValues}
                                                        />
                                                    ) : null}
                                                </div>
                                            );
                                        })
                                    )}

                                    {formError ? (
                                        <div role="alert" className="flex flex-col gap-2 alert alert-danger">
                                            <p className="leading-relaxed">{formError}</p>
                                            {reloadRequired ? (
                                                <div>
                                                    <Button
                                                        type="button"
                                                        variant="secondary"
                                                        size="sm"
                                                        onClick={reloadPage}
                                                    >
                                                        Muat ulang halaman
                                                    </Button>
                                                </div>
                                            ) : null}
                                        </div>
                                    ) : null}

                                    {fields.length > 0 ? (
                                        <div className="flex flex-wrap items-center gap-2 pt-1">
                                            <Button type="submit" disabled={submitting}>
                                                {submitting ? 'Mengirim…' : 'Kirim jawaban'}
                                            </Button>
                                        </div>
                                    ) : null}
                                </form>
                            )}

                            {!visitorGate ? <PublicVerifyPanel key={slug} slug={slug} /> : null}
                        </>
                    ) : null}

                    <footer className="text-center text-[11px] text-muted">Dikirim melalui Nuralink</footer>
                </main>
            </div>
        </>
    );
}

function GoogleGlyph({ className = '' }: { className?: string }) {
    return (
        <svg viewBox="0 0 48 48" className={className} aria-hidden="true" focusable="false">
            <path
                fill="#EA4335"
                d="M24 9.5c3.54 0 6.71 1.22 9.21 3.6l6.85-6.85C35.9 2.38 30.47 0 24 0 14.62 0 6.51 5.38 2.56 13.22l7.98 6.19C12.43 13.72 17.74 9.5 24 9.5Z"
            />
            <path
                fill="#4285F4"
                d="M46.98 24.55c0-1.57-.15-3.09-.38-4.55H24v9.02h12.94c-.58 2.96-2.26 5.48-4.78 7.18l7.73 6c4.51-4.18 7.09-10.36 7.09-17.65Z"
            />
            <path
                fill="#FBBC05"
                d="M10.53 28.59c-.48-1.45-.76-2.99-.76-4.59s.27-3.14.76-4.59l-7.98-6.19C.92 16.46 0 20.12 0 24c0 3.88.92 7.54 2.56 10.78l7.97-6.19Z"
            />
            <path
                fill="#34A853"
                d="M24 48c6.48 0 11.93-2.13 15.89-5.81l-7.73-6c-2.15 1.45-4.92 2.3-8.16 2.3-6.26 0-11.57-4.22-13.47-9.91l-7.98 6.19C6.51 42.62 14.62 48 24 48Z"
            />
        </svg>
    );
}
