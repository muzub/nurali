import { useEffect, useRef, useState, type ChangeEvent } from 'react';

import Button from '../ui/Button';

const MAX_IMAGE_BYTES = 5 * 1024 * 1024;
const ACCEPTED_TYPES = new Set(['image/png', 'image/jpeg', 'image/webp']);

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

function errorMessageFromBody(body: unknown): string {
    if (typeof body !== 'object' || body === null) {
        return '';
    }
    const record = body as Record<string, unknown>;
    const fieldErrors = record.field_errors;
    if (typeof fieldErrors === 'object' && fieldErrors !== null) {
        for (const value of Object.values(fieldErrors as Record<string, unknown>)) {
            if (typeof value === 'string' && value.trim() !== '') {
                return value.trim();
            }
        }
    }
    return typeof record.message === 'string' ? record.message.trim() : '';
}

interface MicrositeMediaPickerProps {
    inputId: string;
    micrositeId: string;
    label: string;
    hint: string;
    mediaId: string;
    preview: 'avatar' | 'background';
    disabled: boolean;
    error?: string;
    onChange: (mediaId: string) => void;
}

export default function MicrositeMediaPicker({
    inputId,
    micrositeId,
    label,
    hint,
    mediaId,
    preview,
    disabled,
    error,
    onChange,
}: MicrositeMediaPickerProps) {
    const inputRef = useRef<HTMLInputElement>(null);
    const [uploading, setUploading] = useState(false);
    const [uploadError, setUploadError] = useState('');
    const [status, setStatus] = useState('');
    const [previewFailed, setPreviewFailed] = useState(false);
    const trimmedId = (mediaId ?? '').trim();
    const previewUrl =
        trimmedId !== '' ? `/microsites/${encodeURIComponent(micrositeId)}/media/${encodeURIComponent(trimmedId)}` : '';
    const shownError = uploadError || error || '';

    useEffect(() => {
        setPreviewFailed(false);
    }, [previewUrl]);

    async function handleFileChange(event: ChangeEvent<HTMLInputElement>) {
        const file = event.target.files?.[0] ?? null;
        event.target.value = '';
        if (!file || uploading || disabled) {
            return;
        }
        setUploadError('');
        setStatus('');
        if (!ACCEPTED_TYPES.has(file.type)) {
            setUploadError('Format gambar harus PNG, JPEG, atau WebP.');
            return;
        }
        if (file.size > MAX_IMAGE_BYTES) {
            setUploadError('Ukuran gambar melebihi 5 MB.');
            return;
        }

        setUploading(true);
        try {
            const formData = new FormData();
            formData.append('kind', 'image');
            formData.append('file', file);
            const headers: Record<string, string> = {
                Accept: 'application/json',
                'X-Requested-With': 'XMLHttpRequest',
            };
            const xsrf = readXsrfToken();
            if (xsrf) {
                headers['X-XSRF-TOKEN'] = xsrf;
            }
            const response = await fetch(`/microsites/${encodeURIComponent(micrositeId)}/media`, {
                method: 'POST',
                credentials: 'same-origin',
                headers,
                body: formData,
            });
            const body: unknown = await response.json().catch(() => null);
            if (!response.ok) {
                setUploadError(errorMessageFromBody(body) || 'Gambar gagal diunggah. Coba lagi.');
                return;
            }
            const media =
                typeof body === 'object' && body !== null
                    ? ((body as { media?: unknown }).media as Record<string, unknown> | undefined)
                    : undefined;
            const id = typeof media?.id === 'string' ? media.id.trim() : '';
            if (id === '') {
                setUploadError('Respons unggahan tidak valid.');
                return;
            }
            const originalName =
                typeof media?.original_name === 'string' && media.original_name.trim() !== ''
                    ? media.original_name.trim()
                    : file.name;
            onChange(id);
            setStatus(`Gambar terunggah: ${originalName}. Simpan draf untuk menerapkan perubahan.`);
        } catch {
            setUploadError('Tidak dapat terhubung ke server. Periksa koneksi lalu coba lagi.');
        } finally {
            setUploading(false);
        }
    }

    return (
        <div className="flex flex-col gap-3 surface-inset p-3.5">
            <div className="flex flex-col gap-1">
                <p className="text-xs font-semibold text-ink">{label}</p>
                <p className="text-xs leading-relaxed text-muted">{hint}</p>
            </div>

            <input
                ref={inputRef}
                id={inputId}
                type="file"
                accept="image/png,image/jpeg,image/webp"
                className="sr-only"
                onChange={(event) => {
                    void handleFileChange(event);
                }}
                disabled={disabled || uploading}
                aria-invalid={shownError ? true : undefined}
                aria-describedby={shownError ? `${inputId}-error` : undefined}
            />

            {trimmedId !== '' ? (
                <div className="flex flex-wrap items-start gap-3">
                    {previewUrl !== '' && !previewFailed ? (
                        <img
                            src={previewUrl}
                            alt=""
                            onError={() => setPreviewFailed(true)}
                            className={
                                preview === 'avatar'
                                    ? 'h-20 w-20 shrink-0 rounded-[var(--r-lg)] border border-[var(--border)] object-cover sm:h-24 sm:w-24'
                                    : 'h-24 w-full max-w-[16rem] shrink-0 rounded-[var(--r-md)] border border-[var(--border)] object-cover'
                            }
                        />
                    ) : (
                        <div
                            className={
                                preview === 'avatar'
                                    ? 'flex h-20 w-20 shrink-0 items-center justify-center rounded-[var(--r-lg)] border border-dashed border-[var(--border)] bg-[var(--surface)] text-xs text-muted sm:h-24 sm:w-24'
                                    : 'flex h-24 w-full max-w-[16rem] shrink-0 items-center justify-center rounded-[var(--r-md)] border border-dashed border-[var(--border)] bg-[var(--surface)] text-xs text-muted'
                            }
                        >
                            Pratinjau tidak tersedia
                        </div>
                    )}
                    <div className="flex min-w-0 flex-1 flex-col gap-1.5">
                        <p className="text-xs leading-relaxed text-muted">
                            Media tersimpan sebagai berkas microsite dan tampil di halaman publik setelah diterbitkan.
                        </p>
                        <div className="flex flex-wrap items-center gap-2">
                            <Button
                                type="button"
                                variant="secondary"
                                size="sm"
                                onClick={() => inputRef.current?.click()}
                                disabled={disabled || uploading}
                            >
                                {uploading ? 'Mengunggah…' : 'Ganti gambar'}
                            </Button>
                            <Button
                                type="button"
                                variant="ghost"
                                size="sm"
                                onClick={() => {
                                    setStatus('');
                                    setUploadError('');
                                    onChange('');
                                }}
                                disabled={disabled || uploading}
                            >
                                Hapus media
                            </Button>
                        </div>
                    </div>
                </div>
            ) : (
                <div>
                    <Button
                        type="button"
                        variant="secondary"
                        size="sm"
                        onClick={() => inputRef.current?.click()}
                        disabled={disabled || uploading}
                    >
                        {uploading ? 'Mengunggah…' : 'Unggah gambar'}
                    </Button>
                    <p className="mt-2 text-xs leading-relaxed text-muted">PNG, JPEG, atau WebP. Maksimal 5 MB.</p>
                </div>
            )}

            {uploading ? (
                <p role="status" className="text-xs text-muted">
                    Mengunggah gambar…
                </p>
            ) : null}
            {status !== '' && !uploading ? (
                <p role="status" className="text-xs font-medium text-ink">
                    {status}
                </p>
            ) : null}
            {shownError ? (
                <p id={`${inputId}-error`} role="alert" className="text-xs leading-relaxed text-[var(--danger-ink)]">
                    {shownError}
                </p>
            ) : null}
        </div>
    );
}
