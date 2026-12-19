import type { MessageTemplate, MessageTemplateGroup } from '../../types';
import Badge from '../ui/Badge';

const CHANNEL_LABELS: Record<string, string> = {
    email: 'Email',
    whatsapp: 'WhatsApp',
    telegram: 'Telegram',
    discussion: 'Diskusi',
};

type BadgeTone = 'neutral' | 'success' | 'info' | 'warning';

export function channelLabel(channel: string): string {
    return CHANNEL_LABELS[channel] ?? channel;
}

export function channelTone(channel: string): BadgeTone {
    if (channel === 'email') {
        return 'info';
    }

    if (channel === 'whatsapp') {
        return 'success';
    }

    if (channel === 'telegram') {
        return 'info';
    }

    return 'neutral';
}

interface MessageTemplateGroupListProps {
    groups: MessageTemplateGroup[];
    templates: MessageTemplate[];
    selectedGroupId: string | null;
    errorCountByGroup: Record<string, number>;
    onSelect: (groupId: string) => void;
}

export default function MessageTemplateGroupList({
    groups,
    templates,
    selectedGroupId,
    errorCountByGroup,
    onSelect,
}: MessageTemplateGroupListProps) {
    return (
        <section aria-label="Grup template" className="card-surface lg:sticky lg:top-24">
            <div className="border-b border-black/8 px-4 py-4">
                <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                    Grup template
                </h2>
                <p className="mt-1 text-xs leading-relaxed text-muted">
                    Pilih grup untuk melihat dan mengubah template pesannya.
                </p>
            </div>

            <ul className="flex max-h-[70vh] flex-col gap-1 overflow-y-auto p-2">
                {groups.map((group) => {
                    const count = templates.filter((template) => template.group === group.id).length;
                    const selected = group.id === selectedGroupId;
                    const errorCount = errorCountByGroup[group.id] ?? 0;

                    return (
                        <li key={group.id}>
                            <button
                                type="button"
                                onClick={() => onSelect(group.id)}
                                aria-pressed={selected}
                                className={`flex w-full flex-col gap-2 rounded-xl border px-3 py-2.5 text-left transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus ${
                                    selected
                                        ? 'border-primary bg-primary/5'
                                        : 'border-transparent hover:border-black/8 hover:bg-black/[0.035]'
                                }`}
                            >
                                <span className="flex items-start justify-between gap-2">
                                    <span className={`text-sm font-semibold ${selected ? 'text-primary' : 'text-ink'}`}>
                                        {group.label}
                                    </span>
                                    {errorCount > 0 ? (
                                        <span
                                            aria-label={`${errorCount} kesalahan pada grup ini`}
                                            className="inline-flex min-w-5 items-center justify-center rounded-[var(--r-sm)] border border-[color-mix(in_srgb,var(--danger)_26%,var(--border))] bg-[color-mix(in_srgb,var(--danger)_10%,var(--surface))] px-1.5 text-xs font-semibold text-[var(--danger-ink)]"
                                        >
                                            {errorCount}
                                        </span>
                                    ) : null}
                                </span>
                                <span className="flex flex-wrap items-center gap-1.5">
                                    <Badge tone={channelTone(group.channel)}>{channelLabel(group.channel)}</Badge>
                                    <Badge tone={group.selectable ? 'info' : 'warning'}>
                                        {group.selectable ? 'Pilihan' : 'Otomatis'}
                                    </Badge>
                                    <span className="ml-auto text-[11px] text-muted">{count} template</span>
                                </span>
                            </button>
                        </li>
                    );
                })}
            </ul>
        </section>
    );
}
