import { Form, Head } from '@inertiajs/react';

import { buttonClasses } from '../../components/ui/Button';

const inputClasses =
    'h-11 w-full rounded-lg border border-line bg-white px-3 text-sm text-ink placeholder:text-muted/70 transition-colors focus:border-focus focus:outline-2 focus:outline-offset-0 focus:outline-focus/40';

export default function Login() {
    return (
        <>
            <Head title="Masuk · Nuralink" />

            <div className="flex min-h-screen items-center justify-center bg-canvas px-4 py-10 font-sans text-ink">
                <div className="grid w-full max-w-4xl overflow-hidden rounded-2xl border border-line bg-white shadow-[0_12px_32px_-12px_rgba(38,51,42,0.18)] md:grid-cols-[1.05fr_1fr]">
                    <aside className="hidden flex-col justify-between bg-primary p-9 text-white md:flex">
                        <div className="flex items-center gap-3">
                            <span className="flex h-10 w-10 items-center justify-center rounded-xl bg-white/15 font-display text-lg font-extrabold">
                                N
                            </span>
                            <span className="font-display text-lg font-extrabold tracking-tight">Nuralink</span>
                        </div>

                        <div className="flex flex-col gap-3">
                            <p className="text-xs font-semibold tracking-[0.18em] text-white/70 uppercase">
                                Workspace operator
                            </p>
                            <h2 className="font-display text-2xl leading-snug font-extrabold">
                                Satu workspace untuk formulir, microsite, tautan, dan layanan Anda.
                            </h2>
                            <p className="text-sm leading-relaxed text-white/80">
                                Masuk untuk mengelola proyek workspace. Backend yang sama melayani web dan API mobile
                                tanpa duplikasi logika.
                            </p>
                        </div>

                        <p className="text-xs text-white/60">Web-first · Mobile-ready</p>
                    </aside>

                    <main className="flex flex-col justify-center p-7 sm:p-10">
                        <div className="mb-6 flex items-center gap-3 md:hidden">
                            <span className="flex h-9 w-9 items-center justify-center rounded-xl bg-primary font-display text-base font-extrabold text-white">
                                N
                            </span>
                            <span className="font-display text-base font-extrabold tracking-tight">Nuralink</span>
                        </div>

                        <h1 className="font-display text-2xl font-extrabold tracking-tight">Masuk</h1>
                        <p className="mt-1 text-sm text-muted">Gunakan email dan kata sandi akun workspace Anda.</p>

                        <Form action="/login" method="post" className="mt-6 flex flex-col gap-4">
                            {({ errors, processing }) => (
                                <>
                                    <div className="flex flex-col gap-1.5">
                                        <label
                                            htmlFor="email"
                                            className="text-xs font-semibold tracking-wide text-ink/80 uppercase"
                                        >
                                            Email
                                        </label>
                                        <input
                                            id="email"
                                            name="email"
                                            type="email"
                                            autoComplete="username"
                                            placeholder="nama@institusi.ac.id"
                                            className={inputClasses}
                                            required
                                        />
                                        {errors.email ? (
                                            <p role="alert" className="text-xs text-rose-700">
                                                {errors.email}
                                            </p>
                                        ) : null}
                                    </div>

                                    <div className="flex flex-col gap-1.5">
                                        <label
                                            htmlFor="password"
                                            className="text-xs font-semibold tracking-wide text-ink/80 uppercase"
                                        >
                                            Kata sandi
                                        </label>
                                        <input
                                            id="password"
                                            name="password"
                                            type="password"
                                            autoComplete="current-password"
                                            placeholder="••••••••"
                                            className={inputClasses}
                                            required
                                        />
                                        {errors.password ? (
                                            <p role="alert" className="text-xs text-rose-700">
                                                {errors.password}
                                            </p>
                                        ) : null}
                                    </div>

                                    <button
                                        type="submit"
                                        disabled={processing}
                                        className={buttonClasses('primary', 'md', 'mt-1 h-11 w-full')}
                                    >
                                        {processing ? 'Memproses…' : 'Masuk'}
                                    </button>
                                </>
                            )}
                        </Form>

                        <div className="mt-6 rounded-xl border border-line bg-canvas px-4 py-3 text-xs leading-relaxed text-muted">
                            <span className="font-semibold text-ink">Akun demo lokal:</span> admin@nuralink.test ·
                            password <span className="font-mono">password</span>
                        </div>
                    </main>
                </div>
            </div>
        </>
    );
}
