import { Head, Link } from '@inertiajs/react';

import { buttonClasses } from '../components/ui/Button';

interface Props {
    error: {
        status: number;
        message: string;
    };
}

export default function Error({ error }: Props) {
    return (
        <>
            <Head title={`${error.status} · Nuralink`} />

            <div className="relative flex min-h-screen items-center justify-center overflow-hidden bg-canvas px-6 py-10 font-sans text-ink">
                <div
                    aria-hidden="true"
                    className="pointer-events-none absolute inset-0 bg-[radial-gradient(56rem_36rem_at_50%_-10%,rgba(15,122,79,0.10),transparent_60%)]"
                />

                <main className="animate-scale-in relative flex w-full max-w-md flex-col items-center gap-3 rounded-[var(--r-lg)] bg-white px-8 py-12 text-center shadow-float ring-1 ring-black/5">
                    <span className="font-display text-[56px] leading-none font-semibold tracking-[-0.04em] text-primary">
                        {error.status}
                    </span>
                    <p className="text-[15px] leading-relaxed text-muted">{error.message}</p>
                    <Link href="/projects" className={buttonClasses('primary', 'md', 'mt-3')}>
                        Kembali ke Projects
                    </Link>
                </main>
            </div>
        </>
    );
}
