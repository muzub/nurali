export interface ReviewErrorResolution {
    message: string;
    conflict: boolean;
}

const REVIEW_CODE_MESSAGES: Record<string, string> = {
    REJECTION_BASIS_REQUIRED: 'Penolakan membutuhkan alasan yang jelas.',
    REOPEN_IMPACT_REQUIRED: 'Centang pernyataan dampak sebelum membuka kembali.',
    INVALID_REVIEW: 'Aksi review tidak valid. Periksa kembali data yang diisi.',
    REVIEW_CONFLICT: 'Respons telah berubah di tempat lain. Muat ulang halaman sebelum mencoba lagi.',
    INVALID_REVIEW_ACTION: 'Aksi review tidak dikenal.',
    INVALID_REVIEW_STATUS: 'Status review yang dipilih tidak valid.',
    REVIEW_NOT_APPLICABLE: 'Review tidak berlaku untuk respons ini.',
    REVIEW_NOT_OWNER: 'Hanya peninjau yang ditugaskan yang dapat melakukan aksi ini.',
    REVIEW_FINAL: 'Respons sudah final. Buka kembali terlebih dahulu untuk mengubah keputusan.',
    REVIEW_NOT_STARTED: 'Mulai review terlebih dahulu sebelum mengambil keputusan.',
    REVIEW_REASON_REQUIRED: 'Alasan review wajib diisi.',
    INVALID_WORKFLOW: 'Alur review tidak valid untuk respons ini.',
    INVALID_REVIEW_CHECKS: 'Data pemeriksaan review tidak valid.',
    REVIEW_EVIDENCE_REQUIRED: 'Pilih minimal satu bukti untuk kriteria yang dinyatakan sesuai.',
    REVIEW_CHECK_NOTE_REQUIRED:
        'Tuliskan catatan untuk kriteria yang tidak valid, perlu informasi, atau tidak berlaku.',
    REVIEW_NOT_APPLICABLE_FORBIDDEN: 'Kriteria ini tidak mengizinkan status Tidak berlaku.',
    REVIEW_INCOMPLETE: 'Lengkapi semua kriteria review sebelum menyetujui.',
    INVALID_REVIEW_EVIDENCE: 'Pilih bukti yang tersedia dan relevan untuk kriteria ini.',
    REVIEW_LATEST_REPLY_REQUIRED: 'Sertakan bukti balasan klarifikasi terbaru untuk kriteria yang dinyatakan sesuai.',
};

export function resolveReviewErrors(
    raw: Record<string, string | undefined> | null | undefined,
    fallback: string,
): ReviewErrorResolution {
    if (!raw) {
        return { message: fallback, conflict: false };
    }

    const entries = Object.entries(raw).filter(
        (entry): entry is [string, string] => typeof entry[1] === 'string' && entry[1].trim() !== '',
    );

    if (entries.length === 0) {
        return { message: fallback, conflict: false };
    }

    const combined = entries.map(([key, value]) => `${key} ${value}`).join(' ');

    for (const [code, message] of Object.entries(REVIEW_CODE_MESSAGES)) {
        if (combined.includes(code)) {
            return { message, conflict: code === 'REVIEW_CONFLICT' };
        }
    }

    const [firstKey, firstValue] = entries[0] as [string, string];
    const lowered = `${firstKey} ${firstValue}`.toLowerCase();
    const conflict =
        lowered.includes('conflict') ||
        lowered.includes('konflik') ||
        lowered.includes('revision') ||
        lowered.includes('revisi') ||
        lowered.includes('di tempat lain');

    return { message: firstValue.trim(), conflict };
}

export function formatSubmissionAnswer(value: unknown): { text: string; redacted: boolean } {
    if (value === null || value === undefined) {
        return { text: '—', redacted: false };
    }

    if (typeof value === 'boolean') {
        return { text: value ? 'Ya' : 'Tidak', redacted: false };
    }

    if (typeof value === 'string') {
        if (value.trim() === '') {
            return { text: '—', redacted: false };
        }

        if (value === '[REDACTED]') {
            return { text: '[REDACTED]', redacted: true };
        }

        return { text: value, redacted: false };
    }

    if (typeof value === 'number') {
        return { text: String(value), redacted: false };
    }

    if (Array.isArray(value)) {
        if (value.length === 0) {
            return { text: '—', redacted: false };
        }

        const parts: string[] = [];
        let redacted = false;

        for (const item of value) {
            const formatted = formatSubmissionAnswer(item);

            if (formatted.redacted) {
                redacted = true;
            }

            if (formatted.text !== '—') {
                parts.push(formatted.text);
            }
        }

        return { text: parts.length > 0 ? parts.join(', ') : '—', redacted };
    }

    if (typeof value === 'object') {
        try {
            const serialized = JSON.stringify(value);

            return { text: serialized && serialized !== '' ? serialized : '—', redacted: false };
        } catch {
            return { text: '—', redacted: false };
        }
    }

    return { text: '—', redacted: false };
}
