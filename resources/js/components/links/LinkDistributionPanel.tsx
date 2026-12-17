import type { AssetDetail } from '../../types';
import { buttonClasses } from '../ui/Button';
import CopyButton from './CopyButton';

interface LinkDistributionPanelProps {
    detail: AssetDetail;
    publicUrl: string;
}

export default function LinkDistributionPanel({ detail, publicUrl }: LinkDistributionPanelProps) {
    const { asset } = detail;
    const qrColor = encodeURIComponent(asset.color || '#10b981');
    const qrPreviewUrl = `/links/${asset.id}/qr?format=svg&size=256&fg=${qrColor}&bg=%23ffffff`;
    const qrSvgUrl = `/links/${asset.id}/qr?format=svg&size=512&fg=${qrColor}&bg=%23ffffff`;
    const qrPngUrl = `/links/${asset.id}/qr?format=png&size=512&fg=${qrColor}&bg=%23ffffff`;
    const published = asset.status === 'Published';
    const title = asset.title.trim() || asset.slug.trim() || 'tautan';

    return (
        <section aria-label="Distribusi dan QR" className="rounded-3xl border border-black/5 bg-white p-6 shadow-card">
            <div className="mb-4">
                <h2 className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink">
                    Distribusi & QR
                </h2>
                <p className="mt-1 text-xs leading-relaxed text-muted">
                    Bagikan tautan publik atau unduh kode QR untuk dicetak dan dibagikan.
                </p>
            </div>

            <div className="flex flex-col gap-4">
                <div className="flex flex-col items-center gap-3 rounded-2xl border border-black/5 bg-black/[0.025] p-4">
                    <img
                        src={qrPreviewUrl}
                        alt={`Kode QR untuk ${title}`}
                        width={256}
                        height={256}
                        className="h-auto w-full max-w-[200px] rounded-lg bg-white"
                    />
                    <div className="flex w-full flex-wrap items-center justify-center gap-2">
                        <a
                            href={qrSvgUrl}
                            target="_blank"
                            download
                            rel="noreferrer"
                            className={buttonClasses('secondary', 'sm')}
                        >
                            Unduh SVG
                        </a>
                        <a
                            href={qrPngUrl}
                            target="_blank"
                            download
                            rel="noreferrer"
                            className={buttonClasses('secondary', 'sm')}
                        >
                            Unduh PNG
                        </a>
                    </div>
                </div>

                <div className="flex flex-col gap-2">
                    {published ? (
                        <>
                            <label htmlFor={`public-url-${asset.id}`} className="field-label">
                                URL publik
                            </label>
                            <input
                                id={`public-url-${asset.id}`}
                                type="text"
                                readOnly
                                value={publicUrl}
                                onFocus={(event) => event.currentTarget.select()}
                                className="input-field h-11 font-mono text-[13px]"
                            />
                            <CopyButton text={publicUrl} className="w-full" />
                        </>
                    ) : (
                        <p
                            role="note"
                            className="rounded-2xl border border-amber-200/70 bg-amber-50 px-3 py-2.5 text-xs leading-relaxed text-amber-900"
                        >
                            Publish untuk mengaktifkan tautan publik
                        </p>
                    )}
                </div>
            </div>
        </section>
    );
}
