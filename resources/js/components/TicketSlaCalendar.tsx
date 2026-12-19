import { router } from '@inertiajs/react';
import { useEffect, useState, type FormEvent } from 'react';

import { WORKSPACE_TIMEZONES } from '../schemas/settings';
import type { ServiceCalendar } from '../types';
import ToggleField from './links/ToggleField';
import Button from './ui/Button';
import { FieldShell, TextField, TextareaField } from './ui/Field';

const WEEKDAYS: ReadonlyArray<{ value: number; label: string; short: string }> = [
    { value: 0, label: 'Minggu', short: 'Min' },
    { value: 1, label: 'Senin', short: 'Sen' },
    { value: 2, label: 'Selasa', short: 'Sel' },
    { value: 3, label: 'Rabu', short: 'Rab' },
    { value: 4, label: 'Kamis', short: 'Kam' },
    { value: 5, label: 'Jumat', short: 'Jum' },
    { value: 6, label: 'Sabtu', short: 'Sab' },
];

const HHMM_PATTERN = /^([01]\d|2[0-3]):[0-5]\d$/;
const DATE_PATTERN = /^\d{4}-\d{2}-\d{2}$/;
const MAX_HOLIDAYS = 366;

interface TicketSlaCalendarProps {
    calendar: ServiceCalendar;
    canEdit: boolean;
}

interface CalendarErrors {
    timezone?: string;
    opens?: string;
    closes?: string;
    weekdays?: string;
    holidays?: string;
    general?: string;
}

function validateCalendar(calendar: ServiceCalendar, holidaysText: string): CalendarErrors {
    if (!calendar.enabled) {
        return {};
    }

    const errors: CalendarErrors = {};
    const timezone = calendar.timezone.trim();
    if (timezone === '') {
        errors.timezone = 'Timezone wajib diisi.';
    } else if (timezone.length > 64) {
        errors.timezone = 'Timezone maksimal 64 karakter.';
    }

    const opens = calendar.opens.trim();
    const closes = calendar.closes.trim();
    if (!HHMM_PATTERN.test(opens)) {
        errors.opens = 'Jam buka harus berformat HH:mm.';
    }
    if (!HHMM_PATTERN.test(closes)) {
        errors.closes = 'Jam tutup harus berformat HH:mm.';
    }
    if (!errors.opens && !errors.closes && opens >= closes) {
        errors.closes = 'Jam tutup harus setelah jam buka.';
    }

    if (calendar.weekdays.length === 0) {
        errors.weekdays = 'Pilih minimal satu hari layanan.';
    } else if (new Set(calendar.weekdays).size !== calendar.weekdays.length) {
        errors.weekdays = 'Hari layanan tidak boleh duplikat.';
    }

    const holidays = holidaysText
        .split('\n')
        .map((line) => line.trim())
        .filter((line) => line !== '');
    if (holidays.length > MAX_HOLIDAYS) {
        errors.holidays = `Maksimal ${MAX_HOLIDAYS} tanggal libur.`;
    } else if (holidays.some((holiday) => !DATE_PATTERN.test(holiday))) {
        errors.holidays = 'Gunakan format YYYY-MM-DD untuk setiap tanggal libur.';
    }

    return errors;
}

export default function TicketSlaCalendar({ calendar, canEdit }: TicketSlaCalendarProps) {
    const [enabled, setEnabled] = useState(calendar.enabled);
    const [timezone, setTimezone] = useState(calendar.timezone);
    const [weekdays, setWeekdays] = useState<number[]>(calendar.weekdays);
    const [opens, setOpens] = useState(calendar.opens);
    const [closes, setCloses] = useState(calendar.closes);
    const [holidaysText, setHolidaysText] = useState(calendar.holidays.join('\n'));
    const [errors, setErrors] = useState<CalendarErrors>({});
    const [processing, setProcessing] = useState(false);

    useEffect(() => {
        setEnabled(calendar.enabled);
        setTimezone(calendar.timezone);
        setWeekdays(calendar.weekdays);
        setOpens(calendar.opens);
        setCloses(calendar.closes);
        setHolidaysText(calendar.holidays.join('\n'));
        setErrors({});
    }, [calendar]);

    function toggleWeekday(day: number) {
        setWeekdays((current) =>
            current.includes(day) ? current.filter((value) => value !== day) : [...current, day].sort((a, b) => a - b),
        );
    }

    function handleSubmit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        if (!canEdit || processing) {
            return;
        }

        const holidays = holidaysText
            .split('\n')
            .map((line) => line.trim())
            .filter((line) => line !== '');
        const payload: ServiceCalendar = {
            enabled,
            timezone: timezone.trim(),
            weekdays: [...weekdays].sort((a, b) => a - b),
            opens: opens.trim(),
            closes: closes.trim(),
            holidays,
        };
        const nextErrors = validateCalendar(payload, holidaysText);
        setErrors(nextErrors);
        if (Object.keys(nextErrors).length > 0) {
            return;
        }

        setProcessing(true);
        router.put(
            '/settings/ticket-sla-calendar',
            {
                enabled: payload.enabled,
                timezone: payload.timezone,
                weekdays: payload.weekdays,
                opens: payload.opens,
                closes: payload.closes,
                holidays: payload.holidays,
            },
            {
                preserveScroll: true,
                onSuccess: () => setErrors({}),
                onError: (serverErrors) => {
                    const general = Object.values(serverErrors)[0];
                    setErrors(general ? { general } : { general: 'Kalender SLA tidak dapat disimpan.' });
                },
                onFinish: () => setProcessing(false),
            },
        );
    }

    return (
        <section aria-label="Kalender SLA tiket" className="card-surface p-5 sm:p-6">
            <div className="mb-4">
                <h2 className="font-display text-lg leading-snug font-semibold tracking-[-0.01em] text-ink">
                    Kalender layanan SLA
                </h2>
                <p className="mt-1 text-xs leading-relaxed text-muted">
                    Atur jam kerja layanan untuk perhitungan SLA tiket. Di luar jam layanan dan pada tanggal libur,
                    waktu SLA berhenti berjalan.
                </p>
            </div>

            {!canEdit ? (
                <p className="mb-4 surface-inset px-4 py-3 text-xs leading-relaxed text-muted">
                    Perubahan kalender membutuhkan izin <span className="font-mono">settings</span>.
                </p>
            ) : null}

            <form onSubmit={handleSubmit} noValidate className="flex flex-col gap-4">
                <ToggleField
                    id="sla-calendar-enabled"
                    label="Aktifkan kalender layanan"
                    description="Saat nonaktif, SLA dihitung terus-menerus tanpa jam kerja."
                    checked={enabled}
                    onChange={(value) => {
                        setEnabled(value);
                        setErrors({});
                    }}
                    disabled={!canEdit}
                />

                {errors.general ? (
                    <p role="alert" className="alert alert-danger">
                        {errors.general}
                    </p>
                ) : null}

                <div className="grid gap-4 sm:grid-cols-3">
                    <TextField
                        id="sla-calendar-timezone"
                        label="Timezone"
                        placeholder="Asia/Jakarta"
                        value={timezone}
                        onChange={(event) => setTimezone(event.target.value)}
                        error={errors.timezone}
                        maxLength={64}
                        disabled={!canEdit}
                        list="sla-calendar-timezones"
                        autoComplete="off"
                        spellCheck={false}
                        className="font-mono"
                    />
                    <datalist id="sla-calendar-timezones">
                        {WORKSPACE_TIMEZONES.map((value) => (
                            <option key={value} value={value} />
                        ))}
                    </datalist>
                    <TextField
                        id="sla-calendar-opens"
                        label="Jam buka"
                        type="time"
                        value={opens}
                        onChange={(event) => setOpens(event.target.value)}
                        error={errors.opens}
                        disabled={!canEdit}
                        className="font-mono"
                    />
                    <TextField
                        id="sla-calendar-closes"
                        label="Jam tutup"
                        type="time"
                        value={closes}
                        onChange={(event) => setCloses(event.target.value)}
                        error={errors.closes}
                        disabled={!canEdit}
                        className="font-mono"
                    />
                </div>

                <FieldShell id="sla-calendar-weekdays" label="Hari layanan" error={errors.weekdays}>
                    <div id="sla-calendar-weekdays" className="flex flex-wrap gap-2">
                        {WEEKDAYS.map((day) => {
                            const active = weekdays.includes(day.value);
                            return (
                                <button
                                    key={day.value}
                                    type="button"
                                    aria-pressed={active}
                                    title={day.label}
                                    disabled={!canEdit}
                                    onClick={() => toggleWeekday(day.value)}
                                    className={`btn ${active ? 'btn-primary' : 'btn-secondary'} h-9 min-w-14 px-3 text-xs`}
                                >
                                    {day.short}
                                </button>
                            );
                        })}
                    </div>
                </FieldShell>

                <TextareaField
                    id="sla-calendar-holidays"
                    label="Tanggal libur"
                    hint="Satu tanggal per baris dengan format YYYY-MM-DD."
                    value={holidaysText}
                    onChange={(event) => setHolidaysText(event.target.value)}
                    error={errors.holidays}
                    rows={4}
                    disabled={!canEdit}
                    placeholder={'2026-08-17\n2026-12-25'}
                    className="font-mono"
                    spellCheck={false}
                />

                {canEdit ? (
                    <div className="flex items-center gap-2 pt-1">
                        <Button type="submit" disabled={processing}>
                            {processing ? 'Menyimpan…' : 'Simpan kalender'}
                        </Button>
                    </div>
                ) : null}
            </form>
        </section>
    );
}
