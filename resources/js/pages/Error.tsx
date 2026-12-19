import { Head, Link } from '@inertiajs/react';

import { buttonClasses } from '../components/ui/Button';
import BrandMark from '../components/ui/BrandMark';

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

            <div className="relative flex min-h-screen items-center justify-center bg-canvas px-4 py-10 font-sans text-ink">
                <div className="pointer-events-none absolute inset-x-0 top-0 h-1 bg-primary" aria-hidden="true" />

                <main className="card-surface animate-scale-in relative flex w-full max-w-md flex-col items-center gap-3 px-6 py-10 text-center sm:px-8 sm:py-12">
                    <BrandMark />
                    <span className="mt-2 font-mono text-4xl font-bold text-primary tabular-nums">{error.status}</span>
                    <p className="max-w-sm text-base leading-relaxed text-muted">{error.message}</p>
                    <Link href="/projects" className={buttonClasses('primary', 'md', 'mt-3')}>
                        Kembali ke Projects
                    </Link>
                </main>
            </div>
        </>
    );
}
