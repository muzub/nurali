import { Head } from '@inertiajs/react';
import { useEffect, useState, type FormEvent } from 'react';

import PublicFormField from '../../components/pages/PublicFormField';
import Button from '../../components/ui/Button';
import { formatDate } from '../../lib/format';
import {
    buildInitialAnswers,
    buildPublicAnswersPayload,
    createIdempotencyKey,
    parseApiError,
    parsePublicPage,
    parseSubmitResponse,
    parseUnlockResponse,
    validatePublicAnswers,
    type ParsedApiError,
    type PublicAnswerValue,
    type PublicAnswers,
    type PublicReceipt,
} from '../../schemas/publicPage';
import type { PageField, PublicPage } from '../../types';

interface PublicPageProps {
    slug: string;
}

const inputClasses =
    'h-10 w-full rounded-lg border border-line bg-white px-3 text-sm text-ink placeholder:text-muted/70 transition-colors focus:border-focus focus:outline-2 focus:outline-offset-0 focus:outline-focus/40 disabled:bg-canvas disabled:text-muted';

async function readJson(response: Response): Promise<unknown> {
    try {
        return (await response.json()) as unknown;
    } catch {
        return null;
    }
}

function mapUnlockError(status: number, err: ParsedApiError): string {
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
                    credentials: 'omit',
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
                    setUnavailable(err.message.trim() || 'Halaman ini tidak tersedia untuk umum.');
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
    }, [slug]);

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
                credentials: 'omit',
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
                credentials: 'omit',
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
    }

    function reloadPage() {
        if (typeof window !== 'undefined') {
            window.location.reload();
        }
    }

    const title = page?.title.trim() || 'Formulir';
    const accent = page && /^#[0-9a-fA-F]{6}$/.test(page.color) ? page.color : '#346348';
    const fields = page?.fields ?? [];
    const locked = Boolean(page && page.locked && !unlockToken);

    return (
        <>
            <Head title={page ? `${title} · Nuralink` : 'Nuralink'} />

            <div className="min-h-screen bg-canvas font-sans text-ink">
                <div className="h-1.5 w-full" style={{ backgroundColor: accent }} aria-hidden="true" />

                <main className="mx-auto flex w-full max-w-2xl flex-col gap-5 px-4 py-8 sm:px-6 sm:py-12">
                    {loading ? (
                        <section
                            role="status"
                            className="rounded-2xl border border-line bg-white p-8 text-center shadow-[0_1px_2px_rgba(38,51,42,0.04)]"
                        >
                            <p className="text-sm text-muted">Memuat formulir…</p>
                        </section>
                    ) : null}

                    {!loading && unavailable ? (
                        <section className="flex flex-col items-center gap-2 rounded-2xl border border-line bg-white p-8 text-center shadow-[0_1px_2px_rgba(38,51,42,0.04)]">
                            <h1 className="font-display text-xl font-extrabold text-ink">Halaman tidak tersedia</h1>
                            <p className="max-w-md text-sm leading-relaxed text-muted">{unavailable}</p>
                        </section>
                    ) : null}

                    {!loading && !unavailable && page ? (
                        <>
                            {!submitted ? (
                                <header className="flex flex-col gap-2 rounded-2xl border border-line bg-white p-5 shadow-[0_1px_2px_rgba(38,51,42,0.04)] sm:p-6">
                                    <h1 className="font-display text-2xl font-extrabold tracking-tight break-words text-ink sm:text-3xl">
                                        {title}
                                    </h1>
                                    {page.description.trim() !== '' ? (
                                        <p className="text-sm leading-relaxed break-words whitespace-pre-wrap text-muted">
                                            {page.description}
                                        </p>
                                    ) : null}
                                </header>
                            ) : null}

                            {locked ? (
                                <section
                                    aria-label="Halaman dilindungi password"
                                    className="flex flex-col gap-4 rounded-2xl border border-line bg-white p-5 shadow-[0_1px_2px_rgba(38,51,42,0.04)] sm:p-6"
                                >
                                    <div className="flex items-start gap-3">
                                        <span
                                            className="flex h-11 w-11 shrink-0 items-center justify-center rounded-xl bg-canvas text-primary ring-1 ring-line"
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
                                            <h2 className="font-display text-base font-bold text-ink">
                                                Halaman ini dilindungi
                                            </h2>
                                            <p className="mt-1 text-sm leading-relaxed text-muted">
                                                Masukkan password untuk membuka dan mengisi formulir.
                                            </p>
                                        </div>
                                    </div>

                                    <form onSubmit={handleUnlockSubmit} noValidate className="flex flex-col gap-4">
                                        <div className="flex flex-col gap-1.5">
                                            <label
                                                htmlFor="public-page-password"
                                                className="text-xs font-semibold tracking-wide text-ink/80 uppercase"
                                            >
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
                                                    className="text-xs text-rose-700"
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
                                    className="flex flex-col items-center gap-4 rounded-2xl border border-line bg-white p-6 text-center shadow-[0_1px_2px_rgba(38,51,42,0.04)] sm:p-8"
                                >
                                    <span
                                        className="flex h-12 w-12 items-center justify-center rounded-full bg-emerald-50 text-emerald-700 ring-1 ring-emerald-200"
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
                                        <h2 className="font-display text-xl font-extrabold text-ink">
                                            Jawaban terkirim
                                        </h2>
                                        <p className="mt-1 text-sm leading-relaxed text-muted">
                                            Terima kasih. Simpan nomor receipt berikut sebagai bukti pengiriman.
                                        </p>
                                    </div>

                                    <dl className="flex w-full max-w-md flex-col rounded-xl border border-line bg-canvas/50 px-4 py-2 text-left text-sm">
                                        <div className="flex flex-col gap-0.5 border-b border-line/70 py-2">
                                            <dt className="text-[11px] font-semibold tracking-wide text-muted uppercase">
                                                Nomor receipt
                                            </dt>
                                            <dd className="font-mono text-base font-bold break-all text-ink">
                                                {submitted.receipt_number}
                                            </dd>
                                        </div>
                                        <div className="flex items-center justify-between gap-3 border-b border-line/70 py-2">
                                            <dt className="text-[11px] font-semibold tracking-wide text-muted uppercase">
                                                Status
                                            </dt>
                                            <dd className="text-right font-medium text-ink">
                                                {submitted.status_label || submitted.status || 'Terkirim'}
                                            </dd>
                                        </div>
                                        <div className="flex items-center justify-between gap-3 py-2">
                                            <dt className="text-[11px] font-semibold tracking-wide text-muted uppercase">
                                                Waktu
                                            </dt>
                                            <dd className="text-right text-ink">
                                                <time dateTime={submitted.submitted_at}>
                                                    {formatDate(submitted.submitted_at) ||
                                                        submitted.submitted_at ||
                                                        '—'}
                                                </time>
                                            </dd>
                                        </div>
                                        {submitted.ticket_token ? (
                                            <div className="flex flex-col gap-0.5 border-t border-line/70 py-2">
                                                <dt className="text-[11px] font-semibold tracking-wide text-muted uppercase">
                                                    Token tiket
                                                </dt>
                                                <dd className="font-mono text-xs font-semibold break-all text-ink">
                                                    {submitted.ticket_token}
                                                </dd>
                                            </div>
                                        ) : null}
                                    </dl>

                                    <Button type="button" variant="secondary" onClick={handleReset}>
                                        Isi lagi
                                    </Button>
                                </section>
                            ) : (
                                <form
                                    onSubmit={handleSubmit}
                                    noValidate
                                    className="flex flex-col gap-5 rounded-2xl border border-line bg-white p-5 shadow-[0_1px_2px_rgba(38,51,42,0.04)] sm:p-6"
                                >
                                    {fields.length === 0 ? (
                                        <p className="rounded-xl border border-dashed border-line bg-canvas/50 px-4 py-6 text-center text-sm text-muted">
                                            Formulir ini belum memiliki pertanyaan.
                                        </p>
                                    ) : (
                                        fields.map((field) => (
                                            <PublicFormField
                                                key={field.id}
                                                field={field}
                                                value={answers[field.id]}
                                                error={fieldErrorFor(field, fieldErrors)}
                                                disabled={submitting}
                                                onChange={(value) => handleAnswerChange(field.id, value)}
                                            />
                                        ))
                                    )}

                                    {formError ? (
                                        <div
                                            role="alert"
                                            className="flex flex-col gap-2 rounded-xl border border-rose-200 bg-rose-50 px-3 py-2.5 text-xs text-rose-800"
                                        >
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
                        </>
                    ) : null}

                    <footer className="text-center text-[11px] text-muted">Dikirim melalui Nuralink</footer>
                </main>
            </div>
        </>
    );
}
