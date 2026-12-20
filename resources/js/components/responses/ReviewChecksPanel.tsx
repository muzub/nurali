import { formatDateTime } from '../../lib/format';
import {
    applicableEvidenceOptions,
    REVIEW_RESULT_OPTIONS,
    REVIEW_RESULT_TONES,
    reviewResultLabel,
    type ReviewCheckDraft,
} from '../../schemas/reviewChecks';
import type { ReviewCheck, ReviewCriterion, ReviewState } from '../../types';
import Badge from '../ui/Badge';
import { FieldShell, TextareaField } from '../ui/Field';

interface ReviewChecksPanelProps {
    reviewState: ReviewState | null;
    drafts: ReviewCheckDraft[];
    editable: boolean;
    disabled: boolean;
    onChange: (drafts: ReviewCheckDraft[]) => void;
}

function findDraft(drafts: ReviewCheckDraft[], criterionId: string): ReviewCheckDraft {
    return (
        drafts.find((draft) => draft.criterion_id === criterionId) ?? {
            criterion_id: criterionId,
            result: '',
            evidence: [],
            note: '',
        }
    );
}

function replaceDraft(drafts: ReviewCheckDraft[], next: ReviewCheckDraft): ReviewCheckDraft[] {
    const exists = drafts.some((draft) => draft.criterion_id === next.criterion_id);
    if (exists) {
        return drafts.map((draft) => (draft.criterion_id === next.criterion_id ? next : draft));
    }
    return [...drafts, next];
}

function activeCheckFor(reviewState: ReviewState, criterionId: string): ReviewCheck | null {
    return (
        (reviewState.checks ?? []).find(
            (check) => check.criterion_id === criterionId && !check.invalidated && check.result.trim() !== '',
        ) ?? null
    );
}

function evidenceLabel(reviewState: ReviewState, evidenceId: string): string {
    return (reviewState.evidence ?? []).find((option) => option.id === evidenceId)?.label ?? evidenceId;
}

function CriterionReadOnlyView({ reviewState, criterion }: { reviewState: ReviewState; criterion: ReviewCriterion }) {
    const check = activeCheckFor(reviewState, criterion.id);
    if (!check) {
        return (
            <p className="text-xs leading-relaxed text-muted">
                Belum diperiksa.{' '}
                {criterion.allow_not_applicable ? 'Kriteria ini mengizinkan status Tidak berlaku.' : ''}
            </p>
        );
    }
    const result = check.result.trim().toLowerCase();
    const checkedAt = check.checked_at ? formatDateTime(check.checked_at) : '';
    return (
        <div className="flex flex-col gap-2">
            <div className="flex flex-wrap items-center gap-2">
                <Badge tone={REVIEW_RESULT_TONES[result] ?? 'neutral'}>{reviewResultLabel(result)}</Badge>
                {checkedAt !== '' ? (
                    <span className="text-xs text-muted">
                        Diperiksa {checkedAt}
                        {typeof check.evidence_revision === 'number' ? ` · revisi ${check.evidence_revision}` : ''}
                    </span>
                ) : null}
            </div>
            {check.evidence.length > 0 ? (
                <p className="text-xs leading-relaxed text-muted">
                    <span className="font-medium text-ink/80">Bukti:</span>{' '}
                    {check.evidence.map((id) => evidenceLabel(reviewState, id)).join(', ')}
                </p>
            ) : null}
            {check.note.trim() !== '' ? (
                <p className="text-sm leading-relaxed break-words whitespace-pre-wrap text-ink">{check.note.trim()}</p>
            ) : null}
        </div>
    );
}

function CriterionEditor({
    reviewState,
    criterion,
    draft,
    disabled,
    onChange,
}: {
    reviewState: ReviewState;
    criterion: ReviewCriterion;
    draft: ReviewCheckDraft;
    disabled: boolean;
    onChange: (next: ReviewCheckDraft) => void;
}) {
    const controlId = `review-check-${criterion.id}`;
    const options = REVIEW_RESULT_OPTIONS.filter(
        (option) => option.value !== 'not_applicable' || criterion.allow_not_applicable === true,
    );
    const evidenceOptions = applicableEvidenceOptions(reviewState, criterion.id);
    const requiredEvidence = reviewState.required_evidence?.[criterion.id] ?? '';
    const requiredLabel = requiredEvidence !== '' ? evidenceLabel(reviewState, requiredEvidence) : '';
    const selectedResult = draft.result.trim().toLowerCase();
    const resultDescription = options.find((option) => option.value === selectedResult)?.description ?? '';
    const missingRequiredEvidence =
        selectedResult === 'verified' && requiredEvidence !== '' && !draft.evidence.includes(requiredEvidence);

    return (
        <div className="flex flex-col gap-3">
            <div className="grid gap-3 md:grid-cols-[minmax(0,220px)_minmax(0,1fr)]">
                <FieldShell
                    id={`${controlId}-result`}
                    label="Hasil pemeriksaan"
                    hint={resultDescription || 'Pilih hasil sesuai kondisi kriteria.'}
                >
                    <select
                        id={`${controlId}-result`}
                        value={draft.result}
                        onChange={(event) => {
                            const nextResult = event.target.value;
                            const nextEvidence =
                                nextResult === 'verified'
                                    ? draft.evidence.filter((id) =>
                                          applicableEvidenceOptions(reviewState, criterion.id).some(
                                              (option) => option.id === id,
                                          ),
                                      )
                                    : [];
                            onChange({ ...draft, result: nextResult, evidence: nextEvidence });
                        }}
                        disabled={disabled}
                        className="select-field h-10"
                    >
                        <option value="">Belum diperiksa</option>
                        {options.map((option) => (
                            <option key={option.value} value={option.value}>
                                {option.label}
                            </option>
                        ))}
                    </select>
                </FieldShell>

                {selectedResult === 'verified' ? (
                    <div className="flex flex-col">
                        <p className="field-label">Bukti</p>
                        {evidenceOptions.length === 0 ? (
                            <p className="surface-inset px-3 py-2 text-xs leading-relaxed text-muted">
                                Belum ada bukti yang tersedia untuk kriteria ini.
                            </p>
                        ) : (
                            <div className="flex max-h-40 flex-col gap-1.5 overflow-y-auto rounded-[var(--r-md)] border border-[var(--border)] bg-[var(--surface)] p-2.5">
                                {evidenceOptions.map((option) => (
                                    <label
                                        key={option.id}
                                        className="flex cursor-pointer items-start gap-2 text-xs leading-relaxed text-ink"
                                    >
                                        <input
                                            type="checkbox"
                                            checked={draft.evidence.includes(option.id)}
                                            onChange={(event) => {
                                                const nextEvidence = event.target.checked
                                                    ? Array.from(new Set([...draft.evidence, option.id]))
                                                    : draft.evidence.filter((id) => id !== option.id);
                                                onChange({ ...draft, evidence: nextEvidence });
                                            }}
                                            disabled={disabled}
                                            className="mt-0.5 h-4 w-4 shrink-0 accent-primary disabled:cursor-not-allowed"
                                        />
                                        <span className="min-w-0 break-words">{option.label || option.id}</span>
                                    </label>
                                ))}
                            </div>
                        )}
                        {requiredLabel !== '' ? (
                            <p
                                className={`mt-1.5 text-xs leading-relaxed ${
                                    missingRequiredEvidence ? 'text-[var(--danger-ink)]' : 'text-muted'
                                }`}
                            >
                                Bukti wajib dari balasan klarifikasi terbaru: {requiredLabel}.
                            </p>
                        ) : null}
                    </div>
                ) : null}
            </div>

            <TextareaField
                id={`${controlId}-note`}
                label="Catatan pemeriksaan"
                placeholder="Catatan opsional; wajib untuk Tidak valid, Perlu informasi, dan Tidak berlaku."
                rows={2}
                hint="Maksimal 2.000 karakter."
                value={draft.note}
                onChange={(event) => onChange({ ...draft, note: event.target.value })}
                maxLength={2000}
                disabled={disabled}
            />
        </div>
    );
}

export default function ReviewChecksPanel({
    reviewState,
    drafts,
    editable,
    disabled,
    onChange,
}: ReviewChecksPanelProps) {
    if (!reviewState || reviewState.criteria.length === 0) {
        return null;
    }
    const filledCount = drafts.filter((draft) => draft.result.trim() !== '').length;
    const invalidatedCount = (reviewState.checks ?? []).filter((check) => check.invalidated).length;

    return (
        <section aria-label="Pemeriksaan review" className="card-surface p-5 sm:p-6">
            <div className="mb-3 flex flex-wrap items-start justify-between gap-2">
                <div className="min-w-0">
                    <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                        Pemeriksaan review
                    </h2>
                    <p className="mt-1 max-w-xl text-xs leading-relaxed text-muted">
                        {editable
                            ? 'Lengkapi hasil pemeriksaan, bukti, dan catatan untuk setiap kriteria. Data ini disimpan bersama aksi review.'
                            : 'Hasil pemeriksaan kriteria untuk respons ini bersifat baca saja pada tahap Anda saat ini.'}
                    </p>
                </div>
                <Badge tone={filledCount === reviewState.criteria.length ? 'success' : 'neutral'}>
                    {filledCount} / {reviewState.criteria.length} diperiksa
                </Badge>
            </div>

            {invalidatedCount > 0 ? (
                <p className="mb-3 surface-inset px-3 py-2 text-xs leading-relaxed text-muted">
                    {invalidatedCount} pemeriksaan sebelumnya telah dibatalkan setelah respons dibuka kembali.
                </p>
            ) : null}

            <div className="flex flex-col gap-3">
                {reviewState.criteria.map((criterion, index) => {
                    const draft = findDraft(drafts, criterion.id);
                    return (
                        <article key={criterion.id} className="flex flex-col gap-3 surface-inset p-3.5">
                            <div className="flex flex-wrap items-start justify-between gap-2">
                                <div className="min-w-0">
                                    <h3 className="text-sm leading-snug font-semibold break-words text-ink">
                                        {index + 1}. {criterion.label || criterion.id}
                                    </h3>
                                    {criterion.allow_not_applicable ? (
                                        <p className="mt-0.5 text-xs text-muted">
                                            Status Tidak berlaku diizinkan untuk kriteria ini.
                                        </p>
                                    ) : null}
                                </div>
                                {editable ? (
                                    <Badge
                                        tone={
                                            draft.result === ''
                                                ? 'neutral'
                                                : (REVIEW_RESULT_TONES[draft.result] ?? 'neutral')
                                        }
                                    >
                                        {draft.result === '' ? 'Belum diperiksa' : reviewResultLabel(draft.result)}
                                    </Badge>
                                ) : null}
                            </div>

                            {editable ? (
                                <CriterionEditor
                                    reviewState={reviewState}
                                    criterion={criterion}
                                    draft={draft}
                                    disabled={disabled}
                                    onChange={(next) => onChange(replaceDraft(drafts, next))}
                                />
                            ) : (
                                <CriterionReadOnlyView reviewState={reviewState} criterion={criterion} />
                            )}
                        </article>
                    );
                })}
            </div>
        </section>
    );
}
