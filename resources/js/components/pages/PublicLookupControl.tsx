import { useEffect, useState } from 'react';

import {
    parseApiError,
    parsePublicLookupOtpStart,
    parsePublicLookupResult,
    type ParsedApiError,
} from '../../schemas/publicPage';
import type { PageField } from '../../types';
import Button from '../ui/Button';

interface PublicLookupControlProps {
    slug: string;
    field: PageField;
    lookupKey: string;
    disabled: boolean;
    onApplyValues: (values: Record<string, string>) => void;
}

type LookupStatus = 'idle' | 'found' | 'miss' | 'auth' | 'error';
type OtpStage = 'closed' | 'ready' | 'code';

async function readJson(response: Response): Promise<unknown> {
    try {
        return (await response.json()) as unknown;
    } catch {
        return null;
    }
}

function lookupErrorMessage(status: number, err: ParsedApiError): string {
    if (status === 429 || err.code === 'RATE_LIMITED') {
        return 'Terlalu banyak percobaan. Tunggu beberapa saat lalu coba lagi.';
    }
    if (status === 503 || err.code === 'LOOKUP_UNAVAILABLE') {
        return err.message.trim() || 'Lookup sedang tidak tersedia. Coba lagi beberapa saat lagi.';
    }
    if (err.code === 'INVALID_FIELD') {
        return 'Kolom ini tidak terhubung ke data master yang valid.';
    }
    return err.message.trim() || 'Gagal mencari data. Coba lagi beberapa saat lagi.';
}

export default function PublicLookupControl({
    slug,
    field,
    lookupKey,
    disabled,
    onApplyValues,
}: PublicLookupControlProps) {
    const [busy, setBusy] = useState(false);
    const [status, setStatus] = useState<LookupStatus>('idle');
    const [message, setMessage] = useState('');
    const [otpStage, setOtpStage] = useState<OtpStage>('closed');
    const [otpBusy, setOtpBusy] = useState(false);
    const [challengeId, setChallengeId] = useState('');
    const [otpMessage, setOtpMessage] = useState('');
    const [otpError, setOtpError] = useState('');
    const [code, setCode] = useState('');

    const key = lookupKey.trim();
    const lookupUrl = `/api/v1/public/pages/${encodeURIComponent(slug)}/lookup`;

    useEffect(() => {
        setStatus('idle');
        setMessage('');
        setOtpStage('closed');
        setOtpError('');
        setChallengeId('');
        setOtpMessage('');
        setCode('');
    }, [lookupKey, field.id]);

    async function runLookup(overrideKey?: string) {
        const value = (overrideKey ?? lookupKey).trim();

        if (busy || value === '') {
            setStatus('error');
            setMessage('Masukkan nilai yang akan dicari.');
            return;
        }

        setBusy(true);
        setStatus('idle');
        setMessage('');

        try {
            const response = await fetch(lookupUrl, {
                method: 'POST',
                headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
                credentials: 'same-origin',
                cache: 'no-store',
                body: JSON.stringify({ field_id: field.id, key: value }),
            });
            const body = await readJson(response);

            if (response.ok) {
                const result = parsePublicLookupResult(body);

                if (!result) {
                    setStatus('error');
                    setMessage('Respons server tidak valid. Coba lagi beberapa saat lagi.');
                    return;
                }

                if (!result.found) {
                    setStatus('miss');
                    setMessage('Data tidak ditemukan.');
                    return;
                }

                const entries = Object.entries(result.field_values);

                if (entries.length > 0) {
                    onApplyValues(Object.fromEntries(entries));
                    setMessage('Data ditemukan dan kolom terkait telah diisi.');
                } else {
                    setMessage('Data ditemukan.');
                }

                setStatus('found');
                setOtpStage('closed');
                setOtpError('');
                return;
            }

            const err = parseApiError(body);

            if (response.status === 403 && err.code === 'LOOKUP_AUTH_REQUIRED') {
                setStatus('auth');
                setMessage('Verifikasi email diperlukan sebelum melihat data ini.');
                setOtpStage('ready');
                setOtpError('');
                setChallengeId('');
                setCode('');
                return;
            }

            setStatus('error');
            setMessage(lookupErrorMessage(response.status, err));
        } catch {
            setStatus('error');
            setMessage('Tidak dapat terhubung ke server. Periksa koneksi lalu coba lagi.');
        } finally {
            setBusy(false);
        }
    }

    async function startOtp() {
        const value = lookupKey.trim();

        if (otpBusy || value === '') {
            setOtpError('Masukkan nilai yang akan dicari terlebih dahulu.');
            return;
        }

        setOtpBusy(true);
        setOtpError('');

        try {
            const response = await fetch(`${lookupUrl}/otp`, {
                method: 'POST',
                headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
                credentials: 'same-origin',
                cache: 'no-store',
                body: JSON.stringify({ field_id: field.id, key: value }),
            });
            const body = await readJson(response);

            if (response.ok) {
                const parsed = parsePublicLookupOtpStart(body);

                if (!parsed) {
                    setOtpError('Respons server tidak valid. Coba lagi beberapa saat lagi.');
                    return;
                }

                setChallengeId(parsed.challenge_id);
                setOtpMessage(
                    parsed.message.trim() || 'Jika data cocok, kode verifikasi telah dikirim ke email terdaftar.',
                );
                setCode('');
                setOtpStage('code');
                return;
            }

            const err = parseApiError(body);
            setOtpError(lookupErrorMessage(response.status, err));
        } catch {
            setOtpError('Tidak dapat terhubung ke server. Periksa koneksi lalu coba lagi.');
        } finally {
            setOtpBusy(false);
        }
    }

    async function verifyOtp() {
        const value = lookupKey.trim();
        const trimmedCode = code.trim();

        if (otpBusy || value === '') {
            return;
        }

        if (!/^\d{6}$/.test(trimmedCode)) {
            setOtpError('Masukkan 6 digit kode verifikasi.');
            return;
        }

        if (challengeId === '') {
            setOtpError('Minta kode verifikasi baru terlebih dahulu.');
            setOtpStage('ready');
            return;
        }

        setOtpBusy(true);
        setOtpError('');

        try {
            const response = await fetch(`${lookupUrl}/verify`, {
                method: 'POST',
                headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
                credentials: 'same-origin',
                cache: 'no-store',
                body: JSON.stringify({
                    field_id: field.id,
                    key: value,
                    challenge_id: challengeId,
                    code: trimmedCode,
                }),
            });
            const body = await readJson(response);

            if (
                response.ok &&
                typeof body === 'object' &&
                body !== null &&
                (body as { verified?: unknown }).verified === true
            ) {
                setCode('');
                setOtpError('');
                setOtpStage('closed');
                setChallengeId('');
                await runLookup(value);
                return;
            }

            const err = parseApiError(body);

            if (response.status === 403 && err.code === 'INVALID_CODE') {
                setOtpError('Kode verifikasi salah atau sudah kedaluwarsa.');
            } else {
                setOtpError(lookupErrorMessage(response.status, err));
            }
        } catch {
            setOtpError('Tidak dapat terhubung ke server. Periksa koneksi lalu coba lagi.');
        } finally {
            setOtpBusy(false);
        }
    }

    const otpInputId = `public-lookup-otp-${field.id}`;
    const messageTone =
        status === 'found'
            ? 'text-[var(--success-ink)]'
            : status === 'error' || status === 'auth'
              ? 'text-rose-700'
              : 'text-muted';

    return (
        <div className="flex flex-col gap-2">
            <div className="flex flex-wrap items-center gap-2">
                <Button
                    type="button"
                    variant="secondary"
                    size="sm"
                    disabled={disabled || busy || key === ''}
                    onClick={() => {
                        void runLookup();
                    }}
                >
                    {busy ? 'Mencari…' : 'Cek data'}
                </Button>
                {message !== '' ? (
                    <p
                        role={status === 'error' || status === 'auth' ? 'alert' : 'status'}
                        className={`text-xs leading-relaxed ${messageTone}`}
                    >
                        {message}
                    </p>
                ) : null}
            </div>

            {otpStage !== 'closed' && !disabled ? (
                <div className="flex flex-col gap-2.5 surface-inset p-3">
                    {otpStage === 'ready' ? (
                        <>
                            <p className="text-xs leading-relaxed text-muted">
                                Data ini dilindungi. Minta kode verifikasi yang akan dikirim ke email terdaftar pada
                                data yang cocok.
                            </p>
                            <div>
                                <Button
                                    type="button"
                                    variant="secondary"
                                    size="sm"
                                    disabled={otpBusy || key === ''}
                                    onClick={() => {
                                        void startOtp();
                                    }}
                                >
                                    {otpBusy ? 'Mengirim…' : 'Kirim kode verifikasi'}
                                </Button>
                            </div>
                        </>
                    ) : (
                        <>
                            {otpMessage !== '' ? (
                                <p role="status" className="text-xs leading-relaxed text-muted">
                                    {otpMessage}
                                </p>
                            ) : null}
                            <div className="flex flex-col gap-1">
                                <label htmlFor={otpInputId} className="text-xs font-medium text-ink">
                                    Kode verifikasi
                                </label>
                                <input
                                    id={otpInputId}
                                    type="text"
                                    inputMode="numeric"
                                    autoComplete="one-time-code"
                                    maxLength={6}
                                    value={code}
                                    onChange={(event) => setCode(event.target.value.replace(/\D+/g, '').slice(0, 6))}
                                    onKeyDown={(event) => {
                                        if (event.key === 'Enter') {
                                            event.preventDefault();
                                            if (code.length === 6) {
                                                void verifyOtp();
                                            }
                                        }
                                    }}
                                    placeholder="6 digit kode"
                                    disabled={otpBusy}
                                    aria-invalid={otpError ? true : undefined}
                                    className="input-field h-10 font-mono"
                                />
                            </div>
                            <div className="flex flex-wrap items-center gap-2">
                                <Button
                                    type="button"
                                    variant="primary"
                                    size="sm"
                                    disabled={otpBusy || code.length !== 6}
                                    onClick={() => {
                                        void verifyOtp();
                                    }}
                                >
                                    {otpBusy ? 'Memverifikasi…' : 'Verifikasi'}
                                </Button>
                                <Button
                                    type="button"
                                    variant="ghost"
                                    size="sm"
                                    disabled={otpBusy || key === ''}
                                    onClick={() => {
                                        void startOtp();
                                    }}
                                >
                                    Kirim ulang kode
                                </Button>
                            </div>
                        </>
                    )}
                    {otpError !== '' ? (
                        <p role="alert" className="text-xs leading-relaxed text-rose-700">
                            {otpError}
                        </p>
                    ) : null}
                </div>
            ) : null}
        </div>
    );
}
