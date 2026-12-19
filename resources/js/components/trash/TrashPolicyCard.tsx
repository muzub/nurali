import { router } from '@inertiajs/react';
import { useEffect, useState, type FormEvent } from 'react';

import { formatDateTime } from '../../lib/format';
import {
    MAX_RETENTION_DAYS,
    MIN_RETENTION_DAYS,
    NETWORK_ERROR_MESSAGE,
    hasPolicyFormErrors,
    parseRetentionDays,
    resolvePolicyErrors,
    resolveTrashHttpException,
    validatePolicyForm,
    type PolicyFormErrors,
} from '../../lib/recycleBin';
import type { TrashPolicy } from '../../types';
import ToggleField from '../links/ToggleField';
import Badge from '../ui/Badge';
import Button from '../ui/Button';
import { TextField } from '../ui/Field';

interface TrashPolicyCardProps {
    policy: TrashPolicy;
    canManage: boolean;
}

const RETENTION_INPUT_ID = 'trash-policy-retention-days';
const AUTO_PURGE_SWITCH_ID = 'trash-policy-auto-purge';
const ACKNOWLEDGE_CHECKBOX_ID = 'trash-policy-acknowledge';
const ACKNOWLEDGE_ERROR_ID = 'trash-policy-acknowledge-error';
const FALLBACK_ERROR = 'Gagal menyimpan kebijakan retensi. Coba lagi beberapa saat lagi.';

function withoutPolicyError(errors: PolicyFormErrors, key: keyof PolicyFormErrors): PolicyFormErrors {
    if (errors[key] === undefined) {
        return errors;
    }

    const next = { ...errors };
    delete next[key];

    return next;
}

export default function TrashPolicyCard({ policy, canManage }: TrashPolicyCardProps) {
    const policyAutoPurge = policy.auto_purge;
    const policyRetentionDays = policy.retention_days;
    const policyUpdatedAt = policy.updated_at ?? '';

    const [autoPurge, setAutoPurge] = useState(policyAutoPurge);
    const [retentionDays, setRetentionDays] = useState(String(policyRetentionDays));
    const [acknowledged, setAcknowledged] = useState(false);
    const [clientErrors, setClientErrors] = useState<PolicyFormErrors>({});
    const [serverErrors, setServerErrors] = useState<PolicyFormErrors>({});
    const [generalError, setGeneralError] = useState<string | null>(null);
    const [saving, setSaving] = useState(false);

    // Re-sync the form from the saved policy whenever the server sends new policy values.
    useEffect(() => {
        setAutoPurge(policyAutoPurge);
        setRetentionDays(String(policyRetentionDays));
        setAcknowledged(false);
        setClientErrors({});
        setServerErrors({});
        setGeneralError(null);
    }, [policyAutoPurge, policyRetentionDays, policyUpdatedAt]);

    const updatedAtLabel = policyUpdatedAt !== '' ? formatDateTime(policyUpdatedAt) : '';
    const retentionError = clientErrors.retention_days ?? serverErrors.retention_days;
    const acknowledgeError = clientErrors.acknowledge_permanent_deletion ?? serverErrors.acknowledge_permanent_deletion;

    function clearFeedback() {
        if (generalError !== null) {
            setGeneralError(null);
        }
    }

    function handleAutoPurgeChange(checked: boolean) {
        setAutoPurge(checked);
        clearFeedback();
        setServerErrors({});
        setClientErrors((previous) =>
            checked ? previous : withoutPolicyError(previous, 'acknowledge_permanent_deletion'),
        );
    }

    function handleRetentionChange(value: string) {
        setRetentionDays(value);
        clearFeedback();
        setClientErrors((previous) => withoutPolicyError(previous, 'retention_days'));
        setServerErrors((previous) => withoutPolicyError(previous, 'retention_days'));
    }

    function handleAcknowledgedChange(checked: boolean) {
        setAcknowledged(checked);
        clearFeedback();
        setClientErrors((previous) => withoutPolicyError(previous, 'acknowledge_permanent_deletion'));
        setServerErrors((previous) => withoutPolicyError(previous, 'acknowledge_permanent_deletion'));
    }

    function handleSubmit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();

        if (!canManage || saving) {
            return;
        }

        const nextClientErrors = validatePolicyForm({
            auto_purge: autoPurge,
            retention_days: retentionDays,
            acknowledge_permanent_deletion: acknowledged,
        });

        setClientErrors(nextClientErrors);
        setServerErrors({});
        setGeneralError(null);

        if (hasPolicyFormErrors(nextClientErrors)) {
            return;
        }

        const parsedRetentionDays = parseRetentionDays(retentionDays);

        if (parsedRetentionDays === null) {
            return;
        }

        router.post(
            '/trash/policy',
            {
                auto_purge: autoPurge,
                retention_days: parsedRetentionDays,
                acknowledge_permanent_deletion: acknowledged,
            },
            {
                preserveScroll: true,
                preserveState: true,
                onStart: () => {
                    setSaving(true);
                    setGeneralError(null);
                },
                onSuccess: () => {
                    setAcknowledged(false);
                    setClientErrors({});
                    setServerErrors({});
                    setGeneralError(null);
                },
                onError: (errors) => {
                    const resolved = resolvePolicyErrors(errors, FALLBACK_ERROR);
                    setServerErrors(resolved.fields);
                    setGeneralError(resolved.general);
                },
                onHttpException: (response) => {
                    setServerErrors({});
                    setGeneralError(resolveTrashHttpException(response, 'policy', FALLBACK_ERROR));

                    return false;
                },
                onNetworkError: () => {
                    setGeneralError(NETWORK_ERROR_MESSAGE);

                    return false;
                },
                onFinish: () => setSaving(false),
            },
        );
    }

    return (
        <section aria-label="Kebijakan retensi" className="card-surface flex flex-col gap-5 p-5 sm:p-6">
            <div className="min-w-0">
                <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                    Kebijakan retensi
                </h2>
                <p className="mt-1 max-w-3xl text-xs leading-relaxed text-muted">
                    Atur berapa lama item terhapus disimpan di recycle bin dan apakah item tersebut dihapus permanen
                    secara otomatis setelah masa retensi berakhir.
                </p>
            </div>

            <div className="surface-inset flex flex-col gap-3 p-4">
                <div className="flex flex-wrap items-center gap-x-3 gap-y-2">
                    <Badge tone={policyAutoPurge ? 'success' : 'neutral'}>
                        Hapus otomatis {policyAutoPurge ? 'aktif' : 'nonaktif'}
                    </Badge>
                    <Badge tone="info">Retensi {policyRetentionDays} hari</Badge>
                    {updatedAtLabel !== '' ? (
                        <span className="text-xs text-muted">
                            Diperbarui{' '}
                            <time dateTime={policyUpdatedAt} title={policyUpdatedAt} className="tabular-nums">
                                {updatedAtLabel}
                            </time>
                        </span>
                    ) : null}
                </div>
                <p className="text-[13px] leading-relaxed text-muted">
                    {policyAutoPurge
                        ? `Hapus otomatis sedang aktif: item terhapus dihapus permanen setelah ${policyRetentionDays} hari dan tidak dapat dipulihkan.`
                        : `Hapus otomatis sedang nonaktif: item terhapus tetap tersimpan sampai dihapus permanen secara manual, dengan masa retensi ${policyRetentionDays} hari bila hapus otomatis diaktifkan.`}
                </p>
            </div>

            {canManage ? (
                <form onSubmit={handleSubmit} noValidate className="flex flex-col gap-4 border-t border-black/5 pt-5">
                    <div className="min-w-0">
                        <h3 className="text-[15px] font-semibold text-ink">Ubah kebijakan retensi</h3>
                        <p className="mt-0.5 text-xs leading-relaxed text-muted">
                            Perubahan berlaku untuk semua item terhapus di workspace ini dan hanya dapat diubah oleh
                            Super Admin.
                        </p>
                    </div>

                    <div className="grid gap-4 sm:grid-cols-[minmax(0,1fr)_minmax(0,220px)] sm:items-start">
                        <ToggleField
                            id={AUTO_PURGE_SWITCH_ID}
                            label="Hapus otomatis setelah masa retensi"
                            description="Item terhapus dihapus permanen secara otomatis saat masa retensi berakhir."
                            checked={autoPurge}
                            onChange={handleAutoPurgeChange}
                            disabled={saving}
                        />

                        <TextField
                            id={RETENTION_INPUT_ID}
                            label="Masa retensi (hari)"
                            type="number"
                            inputMode="numeric"
                            min={MIN_RETENTION_DAYS}
                            max={MAX_RETENTION_DAYS}
                            step={1}
                            value={retentionDays}
                            onChange={(event) => handleRetentionChange(event.target.value)}
                            error={retentionError}
                            hint={`Angka bulat ${MIN_RETENTION_DAYS}–${MAX_RETENTION_DAYS} hari.`}
                            disabled={saving}
                            autoComplete="off"
                        />
                    </div>

                    <div className="flex flex-col gap-1.5">
                        <label
                            htmlFor={ACKNOWLEDGE_CHECKBOX_ID}
                            className={`flex items-start gap-3 rounded-2xl border border-black/5 bg-black/[0.02] px-3.5 py-3 text-[13px] leading-relaxed text-ink transition-colors ${
                                saving ? 'cursor-not-allowed opacity-60' : 'cursor-pointer hover:bg-black/[0.035]'
                            }`}
                        >
                            <input
                                id={ACKNOWLEDGE_CHECKBOX_ID}
                                type="checkbox"
                                checked={acknowledged}
                                onChange={(event) => handleAcknowledgedChange(event.target.checked)}
                                disabled={saving}
                                aria-invalid={acknowledgeError ? true : undefined}
                                aria-describedby={acknowledgeError ? ACKNOWLEDGE_ERROR_ID : undefined}
                                className="mt-0.5 h-4 w-4 shrink-0 accent-rose-600 disabled:cursor-not-allowed"
                            />
                            <span>
                                <span className="font-medium">Saya memahami penghapusan permanen bersifat final</span>
                                <span className="mt-0.5 block text-xs leading-relaxed text-muted">
                                    Wajib dicentang saat hapus otomatis diaktifkan. Item yang melewati masa retensi akan
                                    dihapus permanen tanpa dapat dipulihkan.
                                </span>
                            </span>
                        </label>
                        {acknowledgeError ? (
                            <p
                                id={ACKNOWLEDGE_ERROR_ID}
                                role="alert"
                                className="text-[13px] leading-snug text-rose-700"
                            >
                                {acknowledgeError}
                            </p>
                        ) : null}
                    </div>

                    {generalError !== null ? (
                        <p
                            role="alert"
                            className="rounded-2xl border border-rose-200/70 bg-rose-50 px-3.5 py-2.5 text-[13px] leading-relaxed text-rose-800"
                        >
                            {generalError}
                        </p>
                    ) : null}

                    <div className="flex flex-wrap items-center gap-3">
                        <Button type="submit" disabled={saving} aria-busy={saving || undefined}>
                            {saving ? 'Menyimpan…' : 'Simpan kebijakan'}
                        </Button>
                        <span className="text-xs text-muted">
                            Hanya Super Admin yang dapat mengubah kebijakan retensi.
                        </span>
                    </div>
                </form>
            ) : (
                <p className="rounded-2xl border border-black/5 bg-black/[0.025] px-3.5 py-2.5 text-xs leading-relaxed text-muted">
                    Hanya Super Admin yang dapat mengubah kebijakan retensi.
                </p>
            )}
        </section>
    );
}
