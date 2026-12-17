import type { ReportAbilities } from '../../types';

const noteCardClasses =
    'rounded-2xl border border-black/5 bg-black/[0.02] px-3.5 py-2.5 text-xs leading-relaxed text-muted';

export default function ReportAccessNotes({ abilities }: { abilities: ReportAbilities }) {
    return (
        <section aria-label="Info izin export" className="flex flex-col gap-2">
            {!abilities.export ? (
                <p className={noteCardClasses}>
                    Peran Anda tidak memiliki izin <code className="font-mono text-ink/80">responses</code> dan{' '}
                    <code className="font-mono text-ink/80">export</code>, sehingga pembuatan export baru dinonaktifkan.
                    Riwayat export yang tersedia tetap ditampilkan hanya-baca.
                </p>
            ) : null}
            <p className={noteCardClasses}>
                {abilities.sensitive ? (
                    <>
                        Data sensitif diizinkan ikut terekspor karena peran Anda memiliki izin{' '}
                        <code className="font-mono text-ink/80">sensitive</code>.
                    </>
                ) : (
                    <>Data sensitif/PIN dikecualikan otomatis dari file export.</>
                )}
            </p>
        </section>
    );
}
