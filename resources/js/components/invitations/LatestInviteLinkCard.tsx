import { useEffect, useState } from 'react';

import CopyButton from '../links/CopyButton';
import { buttonClasses } from '../ui/Button';

interface LatestInviteLinkCardProps {
    inviteUrl: string;
}

function toAbsoluteUrl(inviteUrl: string, origin: string): string {
    if (/^https?:\/\//i.test(inviteUrl)) {
        return inviteUrl;
    }

    const path = inviteUrl.startsWith('/') ? inviteUrl : `/${inviteUrl}`;

    return origin !== '' ? `${origin}${path}` : path;
}

export default function LatestInviteLinkCard({ inviteUrl }: LatestInviteLinkCardProps) {
    const [origin, setOrigin] = useState('');

    useEffect(() => {
        setOrigin(window.location.origin);
    }, []);

    const absoluteUrl = toAbsoluteUrl(inviteUrl, origin);

    return (
        <section
            aria-label="Tautan undangan terbaru"
            className="flex flex-col gap-3 rounded-2xl border border-emerald-200 bg-emerald-50/60 p-5 shadow-[0_1px_2px_rgba(38,51,42,0.04)]"
        >
            <div className="flex flex-wrap items-start justify-between gap-2">
                <div>
                    <h2 className="font-display text-base font-bold text-ink">Tautan undangan terbaru</h2>
                    <p className="mt-1 text-xs leading-relaxed text-muted">
                        Bagikan tautan aktivasi ini kepada staf yang diundang. Tautan berlaku sampai masa berlakunya
                        habis.
                    </p>
                </div>
                <span className="inline-flex items-center rounded-full bg-white px-2.5 py-0.5 text-[11px] font-semibold text-emerald-800 ring-1 ring-emerald-200 ring-inset">
                    Siap dikirim
                </span>
            </div>

            <code className="block rounded-xl border border-line bg-white px-3 py-2 font-mono text-xs break-all text-ink">
                {absoluteUrl}
            </code>

            <div className="flex flex-wrap items-center gap-2">
                <CopyButton text={absoluteUrl} label="Salin" />
                <a
                    href={absoluteUrl}
                    target="_blank"
                    rel="noopener noreferrer"
                    className={buttonClasses('secondary', 'sm')}
                >
                    Buka
                </a>
            </div>

            <p className="text-[11px] leading-relaxed text-muted">
                Tautan hanya ditampilkan sekali di halaman ini. Jika hilang, gunakan tombol Kirim ulang pada undangan
                untuk membuat tautan baru.
            </p>
        </section>
    );
}
