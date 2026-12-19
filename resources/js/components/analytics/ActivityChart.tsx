import { useEffect, useMemo, useRef, useState } from 'react';
import type { KeyboardEvent, PointerEvent } from 'react';

import { formatCount, formatLongSeriesDate, formatShortSeriesDate, safeCount } from '../../lib/analytics';
import { useThemeRevision } from '../../lib/theme';
import type { ResponseOverview } from '../../types';

type ActivityPoint = ResponseOverview['time_series'][number];

interface ActivityChartProps {
    timeSeries: ResponseOverview['time_series'];
}

const CHART_HEIGHT = 224;
const PAD_LEFT = 44;
const PAD_RIGHT = 8;
const PAD_TOP = 12;
const PAD_BOTTOM = 10;
const FALLBACK_WIDTH = 720;
const MIN_BAR_WIDTH = 0.75;
const RESPONSE_COLOR = 'var(--primary)';
const CLICK_COLOR = 'var(--accent)';
const GRID_COLOR = 'var(--border)';
const BASELINE_COLOR = 'var(--text-muted)';

interface Scale {
    max: number;
    ticks: number[];
}

interface BarShape {
    path: string;
    color: string;
}

interface BucketShape {
    key: string;
    tooltip: string;
    responses: BarShape | null;
    clicks: BarShape | null;
}

function niceScale(maxValue: number): Scale {
    if (!Number.isFinite(maxValue) || maxValue <= 0) {
        return { max: 1, ticks: [0, 1] };
    }

    const rawStep = maxValue / 4;
    const magnitude = 10 ** Math.floor(Math.log10(rawStep));
    const residual = rawStep / magnitude;
    const step = Math.max(1, (residual <= 1 ? 1 : residual <= 2 ? 2 : residual <= 5 ? 5 : 10) * magnitude);
    const max = Math.ceil(maxValue / step) * step;
    const ticks: number[] = [];

    for (let value = 0; value <= max; value += step) {
        ticks.push(value);
    }

    return { max, ticks };
}

function barPath(x: number, y: number, width: number, height: number, radius: number): string {
    const r = Math.max(0, Math.min(radius, width / 2, height));

    if (r < 0.5) {
        return `M${x} ${y}h${width}v${height}h${-width}Z`;
    }

    return `M${x} ${y + r}Q${x} ${y} ${x + r} ${y}H${x + width - r}Q${x + width} ${y} ${x + width} ${y + r}V${y + height}H${x}Z`;
}

function pointHasActivity(point: ActivityPoint): boolean {
    return safeCount(point.responses) > 0 || safeCount(point.clicks) > 0 || safeCount(point.views) > 0;
}

export default function ActivityChart({ timeSeries }: ActivityChartProps) {
    const themeRevision = useThemeRevision();
    const points = timeSeries ?? [];
    const hasActivity = points.some(pointHasActivity);

    const containerRef = useRef<HTMLDivElement | null>(null);
    const [width, setWidth] = useState(FALLBACK_WIDTH);
    const [activeIndex, setActiveIndex] = useState<number | null>(null);

    useEffect(() => {
        if (!hasActivity) {
            return;
        }

        const element = containerRef.current;

        if (!element) {
            return;
        }

        const measure = () => {
            const next = Math.round(element.getBoundingClientRect().width);

            if (next > 0) {
                setWidth(Math.max(280, next));
            }
        };

        measure();

        if (typeof ResizeObserver === 'undefined') {
            return;
        }

        const observer = new ResizeObserver(measure);
        observer.observe(element);

        return () => observer.disconnect();
    }, [hasActivity]);

    useEffect(() => {
        setActiveIndex(null);
    }, [timeSeries]);

    const chart = useMemo(() => {
        const series = timeSeries ?? [];
        const count = series.length;
        const plotLeft = PAD_LEFT;
        const plotRight = Math.max(plotLeft + 1, width - PAD_RIGHT);
        const plotWidth = plotRight - plotLeft;
        const plotTop = PAD_TOP;
        const plotBottom = CHART_HEIGHT - PAD_BOTTOM;
        const plotHeight = plotBottom - plotTop;

        let totalResponses = 0;
        let totalClicks = 0;
        let peakResponses = 0;
        let peakDate = '';

        for (const point of series) {
            const responses = safeCount(point.responses);
            const clicks = safeCount(point.clicks);

            totalResponses += responses;
            totalClicks += clicks;

            if (responses > peakResponses) {
                peakResponses = responses;
                peakDate = point.date;
            }
        }

        const showClicks = totalClicks > 0;
        const peakValue = series.reduce(
            (max, point) => Math.max(max, safeCount(point.responses), showClicks ? safeCount(point.clicks) : 0),
            0,
        );
        const scale = niceScale(peakValue);
        const slot = count > 0 ? plotWidth / count : plotWidth;
        const gap = Math.min(Math.max(slot * 0.24, 1), 8);
        const singleWidth = Math.min(28, Math.max(MIN_BAR_WIDTH, slot - gap));
        const groupWidth = Math.min(slot * 0.82, 38);
        const subGap = Math.min(groupWidth * 0.12, 3);
        const groupedWidth = Math.max(0.5, (groupWidth - subGap) / 2);
        const groupTotal = groupedWidth * 2 + subGap;

        const heightFor = (value: number): number => (value > 0 ? Math.max(2, (value / scale.max) * plotHeight) : 0);

        const buckets: BucketShape[] = [];

        series.forEach((point, index) => {
            const responses = safeCount(point.responses);
            const clicks = showClicks ? safeCount(point.clicks) : 0;

            if (responses === 0 && clicks === 0) {
                return;
            }

            const slotCenter = plotLeft + index * slot + slot / 2;
            let responseShape: BarShape | null = null;
            let clickShape: BarShape | null = null;

            if (showClicks) {
                const start = slotCenter - groupTotal / 2;

                if (responses > 0) {
                    const height = heightFor(responses);
                    responseShape = {
                        path: barPath(start, plotBottom - height, groupedWidth, height, Math.min(3, groupedWidth / 2)),
                        color: RESPONSE_COLOR,
                    };
                }

                if (clicks > 0) {
                    const height = heightFor(clicks);
                    clickShape = {
                        path: barPath(
                            start + groupedWidth + subGap,
                            plotBottom - height,
                            groupedWidth,
                            height,
                            Math.min(3, groupedWidth / 2),
                        ),
                        color: CLICK_COLOR,
                    };
                }
            } else if (responses > 0) {
                const height = heightFor(responses);
                responseShape = {
                    path: barPath(
                        slotCenter - singleWidth / 2,
                        plotBottom - height,
                        singleWidth,
                        height,
                        Math.min(4, singleWidth / 2),
                    ),
                    color: RESPONSE_COLOR,
                };
            }

            const tooltip = `${formatLongSeriesDate(point.date)} · ${formatCount(responses)} respons · ${formatCount(
                safeCount(point.clicks),
            )} klik tautan · ${formatCount(safeCount(point.views))} tampilan`;

            buckets.push({ key: `${point.date}-${index}`, tooltip, responses: responseShape, clicks: clickShape });
        });

        const firstLabel = count > 0 ? formatShortSeriesDate(series[0].date) : '';
        const lastLabel = count > 0 ? formatShortSeriesDate(series[count - 1].date) : '';
        const middleLabel = count > 0 ? formatShortSeriesDate(series[Math.floor((count - 1) / 2)].date) : '';
        const rawLabels =
            count <= 1 ? [firstLabel] : count === 2 ? [firstLabel, lastLabel] : [firstLabel, middleLabel, lastLabel];
        const xLabels = rawLabels.filter(
            (label, index) => label !== '' && (index === 0 || label !== rawLabels[index - 1]),
        );

        let summary = 'Grafik aktivitas kosong.';

        if (count > 0) {
            const rangeLabel = count === 1 ? firstLabel : `${firstLabel} – ${lastLabel}`;
            summary = `Grafik aktivitas ${rangeLabel}: ${formatCount(totalResponses)} respons`;

            if (showClicks) {
                summary += ` dan ${formatCount(totalClicks)} klik tautan`;
            }

            summary += '.';

            if (peakResponses > 0 && peakDate !== '') {
                summary += ` Puncak ${formatCount(peakResponses)} respons pada ${formatShortSeriesDate(peakDate)}.`;
            }
        }

        return {
            series,
            count,
            plotLeft,
            plotRight,
            plotTop,
            plotBottom,
            plotHeight,
            slot,
            scale,
            buckets,
            totalResponses,
            totalClicks,
            showClicks,
            xLabels,
            summary,
        };
    }, [timeSeries, width]);

    const count = chart.count;
    const shownIndex = count > 0 ? Math.min(activeIndex ?? count - 1, count - 1) : 0;
    const activePoint = count > 0 ? chart.series[shownIndex] : null;

    function handlePointer(event: PointerEvent<HTMLDivElement>) {
        if (count === 0) {
            return;
        }

        const rect = event.currentTarget.getBoundingClientRect();

        if (rect.width <= 0) {
            return;
        }

        const plotWidth = Math.max(1, rect.width - PAD_LEFT - PAD_RIGHT);
        const plotX = event.clientX - rect.left - PAD_LEFT;
        const ratio = Math.min(Math.max(plotX / plotWidth, 0), 0.999999);
        setActiveIndex(Math.floor(ratio * count));
    }

    function handlePointerLeave(event: PointerEvent<HTMLDivElement>) {
        if (typeof document !== 'undefined' && document.activeElement !== event.currentTarget) {
            setActiveIndex(null);
        }
    }

    function handleKeyDown(event: KeyboardEvent<HTMLDivElement>) {
        if (count === 0) {
            return;
        }

        const current = shownIndex;
        let next: number;

        switch (event.key) {
            case 'ArrowLeft':
            case 'ArrowDown':
                next = Math.max(0, current - 1);
                break;
            case 'ArrowRight':
            case 'ArrowUp':
                next = Math.min(count - 1, current + 1);
                break;
            case 'Home':
                next = 0;
                break;
            case 'End':
                next = count - 1;
                break;
            case 'PageUp':
                next = Math.max(0, current - 7);
                break;
            case 'PageDown':
                next = Math.min(count - 1, current + 7);
                break;
            case 'Escape':
                setActiveIndex(null);
                return;
            default:
                return;
        }

        event.preventDefault();
        setActiveIndex(next);
    }

    const header = (
        <div className="flex flex-col gap-3 sm:flex-row sm:items-start sm:justify-between sm:gap-4">
            <div className="min-w-0">
                <h2
                    id="analytics-activity-heading"
                    className="font-display text-[17px] leading-snug font-semibold tracking-[-0.01em] text-ink"
                >
                    Aktivitas
                </h2>
                <p className="mt-1 text-xs leading-relaxed text-muted">
                    Respons dan klik tautan per tanggal pada periode terpilih.
                </p>
            </div>
            {hasActivity ? (
                <ul
                    aria-label="Legenda dan total grafik"
                    className="flex flex-wrap items-center gap-x-4 gap-y-1.5 text-xs text-muted"
                >
                    <li className="inline-flex items-center gap-2 whitespace-nowrap">
                        <span
                            aria-hidden="true"
                            className="h-2.5 w-2.5 rounded-full"
                            style={{ backgroundColor: RESPONSE_COLOR }}
                        />
                        <span>Respons</span>
                        <span className="font-semibold text-ink tabular-nums">{formatCount(chart.totalResponses)}</span>
                    </li>
                    {chart.showClicks ? (
                        <li className="inline-flex items-center gap-2 whitespace-nowrap">
                            <span
                                aria-hidden="true"
                                className="h-2.5 w-2.5 rounded-full"
                                style={{ backgroundColor: CLICK_COLOR }}
                            />
                            <span>Klik tautan</span>
                            <span className="font-semibold text-ink tabular-nums">
                                {formatCount(chart.totalClicks)}
                            </span>
                        </li>
                    ) : null}
                </ul>
            ) : null}
        </div>
    );

    if (!hasActivity || activePoint === null) {
        return (
            <section
                aria-labelledby="analytics-activity-heading"
                className="card-surface flex flex-col gap-4 p-5 sm:p-6"
            >
                {header}
                <div className="surface-inset flex flex-col items-center justify-center gap-2 border-dashed px-6 py-12 text-center">
                    <span
                        aria-hidden="true"
                        className="mb-1 flex h-11 w-11 items-center justify-center rounded-[var(--r-md)] border border-[color-mix(in_srgb,var(--primary)_22%,var(--border))] bg-[color-mix(in_srgb,var(--primary)_10%,var(--surface))] text-primary"
                    >
                        <svg
                            viewBox="0 0 24 24"
                            fill="none"
                            stroke="currentColor"
                            strokeWidth="1.7"
                            strokeLinecap="round"
                            className="h-5 w-5"
                        >
                            <path d="M4 19.5h16" />
                            <path d="M7.5 16v-4M12 16V8M16.5 16v-6.5" />
                        </svg>
                    </span>
                    <p className="text-[15px] leading-snug font-semibold text-ink">
                        Belum ada aktivitas pada periode ini.
                    </p>
                    <p className="max-w-sm text-xs leading-relaxed text-muted">
                        Respons, klik tautan, dan tampilan akan muncul di sini setelah aktivitas tercatat pada rentang
                        tanggal terpilih.
                    </p>
                </div>
            </section>
        );
    }

    const bandWidth = Math.max(chart.slot, 4);
    const bandX = chart.plotLeft + shownIndex * chart.slot + chart.slot / 2 - bandWidth / 2;
    const valueText = `${formatLongSeriesDate(activePoint.date)}: ${formatCount(activePoint.responses)} respons, ${formatCount(activePoint.clicks)} klik tautan, ${formatCount(activePoint.views)} tampilan`;

    return (
        <section aria-labelledby="analytics-activity-heading" className="card-surface flex flex-col gap-4 p-5 sm:p-6">
            {header}

            <div className="surface-inset flex flex-wrap items-center gap-x-5 gap-y-1.5 px-4 py-2.5 text-xs">
                <span className="font-semibold text-ink">{formatLongSeriesDate(activePoint.date)}</span>
                <span className="flex flex-wrap items-center gap-x-4 gap-y-1 text-muted">
                    <span className="inline-flex items-center gap-1.5 whitespace-nowrap">
                        <span
                            aria-hidden="true"
                            className="h-2 w-2 rounded-full"
                            style={{ backgroundColor: RESPONSE_COLOR }}
                        />
                        <span className="font-semibold text-ink tabular-nums">
                            {formatCount(activePoint.responses)}
                        </span>
                        respons
                    </span>
                    <span className="inline-flex items-center gap-1.5 whitespace-nowrap">
                        <span
                            aria-hidden="true"
                            className="h-2 w-2 rounded-full"
                            style={{ backgroundColor: CLICK_COLOR }}
                        />
                        <span className="font-semibold text-ink tabular-nums">{formatCount(activePoint.clicks)}</span>
                        klik tautan
                    </span>
                    <span className="inline-flex items-center gap-1.5 whitespace-nowrap">
                        <span className="font-semibold text-ink tabular-nums">{formatCount(activePoint.views)}</span>
                        tampilan
                    </span>
                </span>
            </div>

            <div>
                <div ref={containerRef} className="relative w-full select-none">
                    <svg
                        key={themeRevision}
                        width={width}
                        height={CHART_HEIGHT}
                        viewBox={`0 0 ${width} ${CHART_HEIGHT}`}
                        role="img"
                        aria-label={chart.summary}
                        className="block h-auto w-full"
                    >
                        {chart.scale.ticks.map((tick) => {
                            const y = chart.plotBottom - (tick / chart.scale.max) * chart.plotHeight;

                            return (
                                <g key={tick}>
                                    <line
                                        x1={chart.plotLeft}
                                        x2={chart.plotRight}
                                        y1={y}
                                        y2={y}
                                        stroke={tick === 0 ? BASELINE_COLOR : GRID_COLOR}
                                        strokeWidth={1}
                                        strokeDasharray={tick === 0 ? undefined : '3 3'}
                                        shapeRendering="crispEdges"
                                    />
                                    <text
                                        x={chart.plotLeft - 8}
                                        y={y + 4}
                                        textAnchor="end"
                                        fontSize={11}
                                        fill="var(--text-muted)"
                                        className="font-mono"
                                    >
                                        {formatCount(tick)}
                                    </text>
                                </g>
                            );
                        })}

                        <rect
                            x={bandX}
                            y={chart.plotTop}
                            width={bandWidth}
                            height={chart.plotHeight}
                            rx={Math.min(6, bandWidth / 2)}
                            fill={RESPONSE_COLOR}
                            opacity={0.08}
                        />

                        {chart.buckets.map((bucket) => (
                            <g key={bucket.key}>
                                <title>{bucket.tooltip}</title>
                                {bucket.responses ? (
                                    <path d={bucket.responses.path} fill={bucket.responses.color} />
                                ) : null}
                                {bucket.clicks ? <path d={bucket.clicks.path} fill={bucket.clicks.color} /> : null}
                            </g>
                        ))}
                    </svg>

                    <div
                        role="slider"
                        tabIndex={0}
                        aria-label="Telusuri tanggal grafik aktivitas"
                        aria-orientation="horizontal"
                        aria-valuemin={0}
                        aria-valuemax={Math.max(0, count - 1)}
                        aria-valuenow={shownIndex}
                        aria-valuetext={valueText}
                        onPointerMove={handlePointer}
                        onPointerDown={handlePointer}
                        onPointerLeave={handlePointerLeave}
                        onBlur={() => setActiveIndex(null)}
                        onKeyDown={handleKeyDown}
                        className="absolute inset-0 cursor-crosshair touch-pan-y rounded-xl focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus"
                    />
                </div>

                <div aria-hidden="true" className="chart-label mt-2 flex items-center justify-between gap-2 text-muted">
                    {chart.xLabels.map((label, index) => (
                        <span key={`${label}-${index}`}>{label}</span>
                    ))}
                </div>
            </div>

            <p className="text-[11px] leading-relaxed text-muted">
                Arahkan kursor ke grafik untuk melihat detail per tanggal, atau fokuskan grafik lalu gunakan tombol
                panah kiri dan kanan.
            </p>
        </section>
    );
}
