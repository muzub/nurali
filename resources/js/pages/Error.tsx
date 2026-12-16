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

            <div className="flex min-h-screen items-center justify-center bg-canvas px-6 font-sans text-ink">
                <main className="flex max-w-md flex-col items-center gap-3 rounded-2xl border border-line bg-white px-8 py-10 text-center shadow-[0_1px_2px_rgba(38,51,42,0.04)]">
                    <span className="font-display text-4xl font-extrabold text-primary">{error.status}</span>
                    <p className="text-sm text-muted">{error.message}</p>
                    <Link href="/projects" className={buttonClasses('secondary', 'sm', 'mt-2')}>
                        Kembali ke Projects
                    </Link>
                </main>
            </div>
        </>
    );
}
