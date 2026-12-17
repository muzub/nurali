import { router } from '@inertiajs/react';
import { useEffect, useRef, useState, type ChangeEvent, type DragEvent } from 'react';

import { formatBytes } from '../../lib/reportExport';
import Button from '../ui/Button';
import { LIBRARY_FORMAT_HINT, normalizeMaxSizeBytes, resolveUploadErrorMessage } from './shared';

interface LibraryUploadPanelProps {
    maxSizeBytes: number;
}

interface SelectedFile {
    key: string;
    signature: string;
    file: File;
}

interface UploadProgress {
    current: number;
    total: number;
    fileName: string;
}

const ACCEPTED_TYPES = [
    '.png',
    '.jpg',
    '.jpeg',
    '.pdf',
    '.docx',
    '.xlsx',
    '.csv',
    '.txt',
    'image/png',
    'image/jpeg',
    'application/pdf',
    'application/vnd.openxmlformats-officedocument.wordprocessingml.document',
    'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet',
    'text/csv',
    'text/plain',
].join(',');

async function uploadFile(file: File, maxSizeBytes: number): Promise<void> {
    let response: Response;

    try {
        response = await fetch(`/library-assets?name=${encodeURIComponent(file.name)}`, {
            method: 'POST',
            credentials: 'same-origin',
            headers: {
                Accept: 'application/json',
                'Content-Type': 'application/octet-stream',
            },
            body: file,
        });
    } catch {
        throw new Error('Tidak dapat terhubung ke server. Periksa koneksi lalu coba lagi.');
    }

    if (response.ok) {
        return;
    }

    let body: unknown = null;

    try {
        body = (await response.json()) as unknown;
    } catch {
        body = null;
    }

    throw new Error(resolveUploadErrorMessage(response.status, body, maxSizeBytes));
}

export default function LibraryUploadPanel({ maxSizeBytes }: LibraryUploadPanelProps) {
    const limitBytes = normalizeMaxSizeBytes(maxSizeBytes);
    const limitLabel = formatBytes(limitBytes);
    const [selected, setSelected] = useState<SelectedFile[]>([]);
    const [error, setError] = useState<string | null>(null);
    const [notice, setNotice] = useState<string | null>(null);
    const [uploading, setUploading] = useState(false);
    const [progress, setProgress] = useState<UploadProgress | null>(null);
    const [dragActive, setDragActive] = useState(false);
    const inputRef = useRef<HTMLInputElement | null>(null);
    const nextKeyRef = useRef(0);

    useEffect(() => {
        function preventWindowFileDrop(event: globalThis.DragEvent) {
            const types = event.dataTransfer ? Array.from(event.dataTransfer.types) : [];

            if (types.includes('Files')) {
                event.preventDefault();
            }
        }

        window.addEventListener('dragover', preventWindowFileDrop);
        window.addEventListener('drop', preventWindowFileDrop);

        return () => {
            window.removeEventListener('dragover', preventWindowFileDrop);
            window.removeEventListener('drop', preventWindowFileDrop);
        };
    }, []);

    function addFiles(incoming: File[]) {
        if (uploading || incoming.length === 0) {
            return;
        }

        const messages = new Set<string>();
        const existingSignatures = new Set(selected.map((item) => item.signature));
        const accepted: SelectedFile[] = [];

        for (const file of incoming) {
            if (file.size === 0) {
                messages.add(`File "${file.name}" kosong dan tidak dapat diunggah.`);
                continue;
            }

            if (file.size > limitBytes) {
                messages.add(`Ukuran file melebihi batas ${limitLabel}.`);
                continue;
            }

            const signature = `${file.name}:${file.size}:${file.lastModified}`;

            if (existingSignatures.has(signature)) {
                continue;
            }

            existingSignatures.add(signature);
            nextKeyRef.current += 1;
            accepted.push({ key: `${signature}:${nextKeyRef.current}`, signature, file });
        }

        if (accepted.length > 0) {
            setSelected((previous) => [...previous, ...accepted]);
        }

        setNotice(null);
        setError(messages.size > 0 ? Array.from(messages).join(' ') : null);
    }

    function handleInputChange(event: ChangeEvent<HTMLInputElement>) {
        const files = event.target.files ? Array.from(event.target.files) : [];
        addFiles(files);
        event.target.value = '';
    }

    function handleDragOver(event: DragEvent<HTMLDivElement>) {
        event.preventDefault();

        if (!uploading) {
            setDragActive(true);
        }
    }

    function handleDragLeave(event: DragEvent<HTMLDivElement>) {
        const nextTarget = event.relatedTarget as Node | null;

        if (nextTarget && event.currentTarget.contains(nextTarget)) {
            return;
        }

        setDragActive(false);
    }

    function handleDrop(event: DragEvent<HTMLDivElement>) {
        event.preventDefault();
        setDragActive(false);

        if (uploading) {
            return;
        }

        const files = event.dataTransfer?.files ? Array.from(event.dataTransfer.files) : [];
        addFiles(files);
    }

    function removeFile(key: string) {
        if (uploading) {
            return;
        }

        setSelected((previous) => previous.filter((item) => item.key !== key));
        setError(null);
    }

    function clearSelection() {
        if (uploading) {
            return;
        }

        setSelected([]);
        setError(null);
        setNotice(null);
    }

    async function handleUpload() {
        if (uploading || selected.length === 0) {
            return;
        }

        const queue = [...selected];
        const total = queue.length;
        const uploadedKeys = new Set<string>();
        const errorMessages: string[] = [];

        setUploading(true);
        setError(null);
        setNotice(null);

        try {
            for (let index = 0; index < queue.length; index += 1) {
                const item = queue[index];

                if (!item) {
                    continue;
                }

                setProgress({ current: index + 1, total, fileName: item.file.name });

                try {
                    await uploadFile(item.file, limitBytes);
                    uploadedKeys.add(item.key);
                } catch (uploadError) {
                    const message =
                        uploadError instanceof Error && uploadError.message.trim() !== ''
                            ? uploadError.message.trim()
                            : 'Gagal mengunggah file. Silakan coba lagi.';
                    errorMessages.push(total > 1 ? `${item.file.name}: ${message}` : message);
                }
            }
        } finally {
            setUploading(false);
            setProgress(null);
        }

        if (uploadedKeys.size > 0) {
            setSelected((previous) => previous.filter((item) => !uploadedKeys.has(item.key)));
            setNotice(`Berhasil mengunggah ${uploadedKeys.size} file.`);
            router.reload({ only: ['assets'] });
        }

        if (errorMessages.length > 0) {
            setError(errorMessages.join(' '));
        }
    }

    const uploadLabel =
        uploading && progress
            ? `Mengunggah ${progress.current} dari ${progress.total}…`
            : uploading
              ? 'Mengunggah…'
              : 'Unggah';

    return (
        <section
            aria-label="Unggah file"
            className="flex flex-col gap-4 rounded-3xl border border-black/5 bg-white p-6 shadow-card"
        >
            <div>
                <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                    Unggah file
                </h2>
                <p className="mt-1 text-xs leading-relaxed text-muted">
                    Tarik dan lepas file ke area unggah atau pilih file dari perangkat. {LIBRARY_FORMAT_HINT} Maksimal{' '}
                    {limitLabel} per file.
                </p>
            </div>

            {error ? (
                <p
                    role="alert"
                    className="rounded-2xl border border-rose-200/70 bg-rose-50 px-3.5 py-2.5 text-xs leading-relaxed text-rose-800"
                >
                    {error}
                </p>
            ) : null}

            {notice ? (
                <p
                    role="status"
                    className="rounded-2xl border border-emerald-200/70 bg-emerald-50 px-3 py-2.5 text-xs leading-relaxed text-emerald-900"
                >
                    {notice}
                </p>
            ) : null}

            <div
                onDragOver={handleDragOver}
                onDragLeave={handleDragLeave}
                onDrop={handleDrop}
                aria-label="Area unggah file"
                className={`flex flex-col items-center justify-center gap-2 rounded-2xl border-2 border-dashed px-4 py-8 text-center transition-colors ${
                    dragActive
                        ? 'border-primary/50 bg-primary/5'
                        : 'border-black/10 bg-black/[0.02] hover:bg-black/[0.03]'
                }`}
            >
                <div
                    aria-hidden="true"
                    className="flex h-11 w-11 items-center justify-center rounded-full bg-white text-primary shadow-sm ring-1 ring-black/5"
                >
                    <svg viewBox="0 0 24 24" fill="none" className="h-5 w-5" stroke="currentColor" strokeWidth="1.8">
                        <path d="M12 16V5m0 0-4 4m4-4 4 4" />
                        <path d="M5 15v2.5A2.5 2.5 0 0 0 7.5 20h9a2.5 2.5 0 0 0 2.5-2.5V15" />
                    </svg>
                </div>
                <p className="text-sm font-medium text-ink">Tarik dan lepas file ke sini</p>
                <p className="text-xs text-muted">atau pilih file dari perangkat Anda.</p>
                <p className="text-[11px] text-muted">
                    {LIBRARY_FORMAT_HINT} Maksimal {limitLabel}.
                </p>

                <input
                    ref={inputRef}
                    id="library-upload-input"
                    type="file"
                    multiple
                    accept={ACCEPTED_TYPES}
                    aria-label="Pilih file untuk diunggah"
                    className="sr-only"
                    onChange={handleInputChange}
                    disabled={uploading}
                />
                <Button
                    type="button"
                    variant="secondary"
                    size="sm"
                    className="mt-2"
                    onClick={() => inputRef.current?.click()}
                    disabled={uploading}
                >
                    Pilih file
                </Button>
            </div>

            {selected.length > 0 ? (
                <div className="flex flex-col gap-2">
                    <div className="flex flex-wrap items-center justify-between gap-2">
                        <p className="text-xs font-semibold text-ink">File terpilih ({selected.length})</p>
                        <Button type="button" variant="ghost" size="sm" onClick={clearSelection} disabled={uploading}>
                            Bersihkan
                        </Button>
                    </div>

                    <ul className="flex flex-col gap-1.5">
                        {selected.map((item) => (
                            <li
                                key={item.key}
                                className="flex items-center justify-between gap-3 rounded-2xl border border-black/5 bg-black/[0.02] px-3 py-2"
                            >
                                <div className="min-w-0">
                                    <p className="truncate text-sm font-medium text-ink" title={item.file.name}>
                                        {item.file.name}
                                    </p>
                                    <p className="text-[11px] text-muted">{formatBytes(item.file.size)}</p>
                                </div>
                                <Button
                                    type="button"
                                    variant="ghost"
                                    size="sm"
                                    onClick={() => removeFile(item.key)}
                                    disabled={uploading}
                                    aria-label={`Buang ${item.file.name} dari pilihan`}
                                >
                                    Buang
                                </Button>
                            </li>
                        ))}
                    </ul>
                </div>
            ) : null}

            <div className="flex flex-wrap items-center gap-3">
                <Button type="button" onClick={() => void handleUpload()} disabled={uploading || selected.length === 0}>
                    {uploadLabel}
                </Button>
                {uploading && progress ? (
                    <p role="status" aria-live="polite" className="min-w-0 text-xs break-all text-muted">
                        Mengunggah {progress.current} dari {progress.total}: {progress.fileName}
                    </p>
                ) : null}
            </div>
        </section>
    );
}
