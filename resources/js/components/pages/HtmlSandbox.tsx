import { useEffect, useMemo, useRef, useState } from 'react';

import {
    HTML_HEIGHT_MIN,
    clearSavedDraft,
    loadSavedDraft,
    parseSandboxMessage,
    saveDraft,
    type SandboxIncomingMessage,
    type SandboxResultMessage,
    type SandboxValues,
} from '../../lib/htmlSandbox';
import type { PublicReceipt } from '../../schemas/publicPage';
import type { HtmlFieldInfo } from '../../types';

export interface HtmlSandboxSubmitResult {
    success: boolean;
    message: string;
    receipt?: PublicReceipt;
}

interface HtmlSandboxProps {
    frameUrl: string;
    token: string;
    fields: HtmlFieldInfo[];
    preview?: boolean;
    autosave?: boolean;
    storageKey?: string | null;
    className?: string;
    onSubmit?: (values: SandboxValues, requestId: string) => Promise<HtmlSandboxSubmitResult>;
    onSuccess?: (result: HtmlSandboxSubmitResult) => void;
}

export default function HtmlSandbox({
    frameUrl,
    token,
    fields,
    preview = false,
    autosave = false,
    storageKey = null,
    className = '',
    onSubmit,
    onSuccess,
}: HtmlSandboxProps) {
    const iframeRef = useRef<HTMLIFrameElement | null>(null);
    const draftRef = useRef<SandboxValues>({});
    const pendingRef = useRef(false);
    const completedRef = useRef(false);
    const onSubmitRef = useRef(onSubmit);
    const onSuccessRef = useRef(onSuccess);
    onSubmitRef.current = onSubmit;
    onSuccessRef.current = onSuccess;

    const [ready, setReady] = useState(false);
    const [height, setHeight] = useState(HTML_HEIGHT_MIN + 80);
    const [submitting, setSubmitting] = useState(false);
    const [error, setError] = useState<string | null>(null);
    const [notice, setNotice] = useState<string | null>(null);

    const allowedIds = useMemo(() => new Set(fields.map((field) => field.id)), [fields]);

    useEffect(() => {
        setReady(false);
        setHeight(HTML_HEIGHT_MIN + 80);
        setError(null);
        setNotice(null);
        setSubmitting(false);
        draftRef.current = {};
        pendingRef.current = false;
        completedRef.current = false;
    }, [frameUrl, token]);

    useEffect(() => {
        function sendToFrame(
            message: SandboxResultMessage | { type: 'tautan:restore'; token: string; values: SandboxValues },
        ) {
            const frame = iframeRef.current;
            if (!frame || !frame.contentWindow) {
                return;
            }
            // The sandboxed frame has an opaque origin, so the parent cannot target a concrete origin.
            frame.contentWindow.postMessage(message, '*');
        }

        function sendResult(success: boolean, message: string) {
            sendToFrame({ type: 'tautan:result', token, success, message });
        }

        function persist(values: SandboxValues, force: boolean) {
            if (preview) {
                return;
            }
            if (storageKey && (force || autosave)) {
                saveDraft(storageKey, values);
            }
        }

        async function handleSubmit(message: Extract<SandboxIncomingMessage, { type: 'tautan:submit' }>) {
            if (pendingRef.current || completedRef.current) {
                return;
            }
            const merged: SandboxValues = { ...draftRef.current, ...message.values };
            draftRef.current = merged;
            persist(merged, true);

            const submit = onSubmitRef.current;
            if (preview || !submit) {
                const text = preview ? 'Mode pratinjau: jawaban tidak dikirim.' : 'Pengumpulan jawaban belum aktif.';
                sendResult(false, text);
                setError(text);
                return;
            }

            pendingRef.current = true;
            setSubmitting(true);
            setError(null);
            setNotice(null);
            let result: HtmlSandboxSubmitResult;
            try {
                result = await submit(merged, message.requestId);
            } catch {
                result = { success: false, message: 'Tidak dapat terhubung ke server. Coba lagi.' };
            }
            pendingRef.current = false;
            setSubmitting(false);
            sendResult(result.success, result.message);
            if (result.success) {
                completedRef.current = true;
                draftRef.current = {};
                clearSavedDraft(storageKey);
                setNotice(result.message.trim() || 'Jawaban berhasil dikirim.');
                onSuccessRef.current?.(result);
            } else {
                setError(result.message.trim() || 'Pengiriman jawaban gagal. Coba lagi.');
            }
        }

        function handleMessage(event: MessageEvent) {
            const frame = iframeRef.current;
            if (!frame || event.source !== frame.contentWindow) {
                return;
            }
            if (event.origin !== 'null') {
                return;
            }
            const message = parseSandboxMessage(event.data, allowedIds, token);
            if (!message) {
                return;
            }
            if (message.type === 'tautan:ready') {
                setReady(true);
                const saved = loadSavedDraft(storageKey);
                if (saved && !preview) {
                    const filtered: SandboxValues = {};
                    for (const [fieldId, value] of Object.entries(saved)) {
                        if (allowedIds.has(fieldId)) {
                            filtered[fieldId] = value;
                        }
                    }
                    if (Object.keys(filtered).length > 0) {
                        draftRef.current = filtered;
                        sendToFrame({ type: 'tautan:restore', token, values: filtered });
                    }
                }
                return;
            }
            if (message.type === 'tautan:height') {
                setHeight(message.height);
                return;
            }
            if (message.type === 'tautan:draft') {
                draftRef.current = message.values;
                persist(message.values, false);
                return;
            }
            if (message.type === 'tautan:submit') {
                void handleSubmit(message);
            }
        }

        window.addEventListener('message', handleMessage);
        return () => window.removeEventListener('message', handleMessage);
    }, [allowedIds, token, preview, autosave, storageKey]);

    return (
        <div className={`flex min-w-0 flex-col gap-2 ${className}`}>
            <div
                className="relative overflow-hidden rounded-[var(--r-md)] border border-[var(--border)] bg-white"
                style={{ minHeight: `${HTML_HEIGHT_MIN}px` }}
            >
                <iframe
                    key={frameUrl}
                    ref={iframeRef}
                    src={frameUrl}
                    title="Formulir HTML"
                    sandbox="allow-scripts allow-forms"
                    referrerPolicy="no-referrer"
                    allow="camera 'none'; microphone 'none'; geolocation 'none'; payment 'none'"
                    className="block w-full border-0 bg-white"
                    style={{ height: `${height}px` }}
                />
                {!ready ? (
                    <div
                        role="status"
                        className="pointer-events-none absolute inset-x-0 top-0 flex items-center justify-center bg-[var(--surface)]/90 px-4 py-6 text-xs text-muted"
                    >
                        Memuat pratinjau HTML…
                    </div>
                ) : null}
                {submitting ? (
                    <div
                        role="status"
                        className="pointer-events-none absolute inset-x-0 bottom-0 flex items-center justify-center bg-[var(--surface)]/90 px-4 py-2 text-xs text-muted"
                    >
                        Mengirim jawaban…
                    </div>
                ) : null}
            </div>
            {error ? (
                <p role="alert" className="alert alert-danger">
                    {error}
                </p>
            ) : null}
            {notice ? (
                <p role="status" className="alert alert-success">
                    {notice}
                </p>
            ) : null}
        </div>
    );
}
