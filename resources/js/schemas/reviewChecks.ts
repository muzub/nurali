import type { ReviewCheckResult, ReviewEvidenceOption, ReviewState } from '../types';

export const REVIEW_RESULT_OPTIONS: readonly {
    value: ReviewCheckResult;
    label: string;
    description: string;
}[] = [
    { value: 'verified', label: 'Sesuai', description: 'Kriteria terpenuhi; pilih minimal satu bukti.' },
    { value: 'unverified', label: 'Belum sesuai', description: 'Kriteria belum dapat diverifikasi.' },
    { value: 'invalid', label: 'Tidak valid', description: 'Kriteria tidak valid; wajib catatan.' },
    { value: 'needs_information', label: 'Perlu informasi', description: 'Perlu klarifikasi tambahan; wajib catatan.' },
    { value: 'not_applicable', label: 'Tidak berlaku', description: 'Kriteria tidak berlaku; wajib catatan.' },
];

export const REVIEW_RESULT_LABELS: Record<string, string> = {
    verified: 'Sesuai',
    unverified: 'Belum sesuai',
    invalid: 'Tidak valid',
    needs_information: 'Perlu informasi',
    not_applicable: 'Tidak berlaku',
};

export const REVIEW_RESULT_TONES: Record<string, 'success' | 'warning' | 'danger' | 'neutral'> = {
    verified: 'success',
    unverified: 'warning',
    invalid: 'danger',
    needs_information: 'warning',
    not_applicable: 'neutral',
};

export interface ReviewCheckDraft {
    criterion_id: string;
    result: string;
    evidence: string[];
    note: string;
}

export interface ReviewCheckPayloadItem {
    criterion_id: string;
    result: string;
    evidence: string[];
    note: string;
    [key: string]: string | string[];
}

export function reviewResultLabel(value: string): string {
    return REVIEW_RESULT_LABELS[value.trim().toLowerCase()] ?? (value.trim() || '-');
}

export function initialReviewCheckDrafts(reviewState: ReviewState | null): ReviewCheckDraft[] {
    return (reviewState?.criteria ?? []).map((criterion) => {
        const existing = (reviewState?.checks ?? []).find(
            (check) => check.criterion_id === criterion.id && !check.invalidated && check.result.trim() !== '',
        );
        return {
            criterion_id: criterion.id,
            result: existing?.result.trim().toLowerCase() ?? '',
            evidence: existing?.evidence ?? [],
            note: existing?.note ?? '',
        };
    });
}

export function applicableEvidenceOptions(
    reviewState: ReviewState | null,
    criterionId: string,
): ReviewEvidenceOption[] {
    return (reviewState?.evidence ?? []).filter(
        (option) =>
            !option.criterion_ids || option.criterion_ids.length === 0 || option.criterion_ids.includes(criterionId),
    );
}

export function buildReviewCheckPayload(drafts: ReviewCheckDraft[]): ReviewCheckPayloadItem[] {
    return drafts
        .filter((draft) => draft.result.trim() !== '')
        .map((draft) => {
            const result = draft.result.trim().toLowerCase();
            return {
                criterion_id: draft.criterion_id,
                result,
                evidence: result === 'verified' ? draft.evidence : [],
                note: draft.note.trim(),
            };
        });
}

export function validateReviewChecks(
    drafts: ReviewCheckDraft[],
    reviewState: ReviewState | null,
    action: 'start' | 'approve' | 'reject',
): string | null {
    const criteria = reviewState?.criteria ?? [];
    if (!reviewState || criteria.length === 0) {
        return null;
    }
    const byId = new Map(drafts.map((draft) => [draft.criterion_id, draft]));
    for (const criterion of criteria) {
        const draft = byId.get(criterion.id);
        if (!draft || draft.result.trim() === '') {
            continue;
        }
        const result = draft.result.trim().toLowerCase();
        if (draft.note.length > 2000) {
            return `Catatan kriteria "${criterion.label}" maksimal 2.000 karakter.`;
        }
        if (result === 'verified') {
            if (draft.evidence.length === 0) {
                return `Pilih minimal satu bukti untuk kriteria "${criterion.label}".`;
            }
            const required = reviewState.required_evidence?.[criterion.id];
            if (typeof required === 'string' && required.trim() !== '' && !draft.evidence.includes(required)) {
                return `Sertakan bukti balasan klarifikasi terbaru untuk kriteria "${criterion.label}".`;
            }
        }
        if (result === 'not_applicable') {
            if (criterion.allow_not_applicable !== true) {
                return `Kriteria "${criterion.label}" tidak mengizinkan status Tidak berlaku.`;
            }
            if (draft.note.trim() === '') {
                return `Tuliskan catatan untuk kriteria "${criterion.label}".`;
            }
        }
        if ((result === 'invalid' || result === 'needs_information') && draft.note.trim() === '') {
            return `Tuliskan catatan untuk kriteria "${criterion.label}".`;
        }
    }
    if (action === 'approve') {
        for (const criterion of criteria) {
            const draft = byId.get(criterion.id);
            if (!draft || draft.result.trim() === '') {
                return `Lengkapi hasil pemeriksaan untuk semua kriteria sebelum menyetujui ("${criterion.label}" belum diisi).`;
            }
            if (matchesBlockingResult(draft.result)) {
                return `Kriteria "${criterion.label}" harus berstatus Sesuai atau Tidak berlaku sebelum menyetujui.`;
            }
        }
    }
    if (action === 'reject') {
        const hasBasis = criteria.some((criterion) => {
            const draft = byId.get(criterion.id);
            if (!draft) {
                return false;
            }
            const result = draft.result.trim().toLowerCase();
            return (result === 'invalid' || result === 'needs_information') && draft.note.trim() !== '';
        });
        if (!hasBasis) {
            return 'Tandai minimal satu kriteria sebagai Tidak valid atau Perlu informasi beserta catatan sebelum menolak.';
        }
    }
    return null;
}

function matchesBlockingResult(result: string): boolean {
    const lowered = result.trim().toLowerCase();
    return lowered === 'unverified' || lowered === 'invalid' || lowered === 'needs_information';
}
