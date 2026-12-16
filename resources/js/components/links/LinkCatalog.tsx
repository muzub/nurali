import { useForm } from '@inertiajs/react';
import { useEffect, useState } from 'react';

import WorkspaceLayout from '../../layouts/WorkspaceLayout';
import {
    createDefaultLinkFormValues,
    hasErrors,
    normalizeLinkServerErrors,
    safeUrl,
    slugify,
    validateLinkForm,
    type LinkFormErrors,
    type LinkFormValues,
} from '../../schemas/shortlink';
import type { Asset, AssetDetail, Project, ShortLinkAbilities } from '../../types';
import EmptyState from '../ui/EmptyState';
import LinkCatalogCard from './LinkCatalogCard';
import LinkCreateForm from './LinkCreateForm';

interface LinkCatalogProps {
    links: Asset[];
    selected: AssetDetail | null;
    projects: Project[];
    abilities: ShortLinkAbilities;
}

export default function LinkCatalog({ links, selected, projects, abilities }: LinkCatalogProps) {
    const [origin, setOrigin] = useState('');
    const [clientErrors, setClientErrors] = useState<LinkFormErrors>({});
    const [slugTouched, setSlugTouched] = useState(false);

    const createForm = useForm<LinkFormValues>(createDefaultLinkFormValues());

    useEffect(() => {
        setOrigin(window.location.origin);
    }, []);

    useEffect(() => {
        setClientErrors({});
    }, [createForm.data.target, createForm.data.title, createForm.data.slug, createForm.data.project_id]);

    const serverErrors = normalizeLinkServerErrors(createForm.errors);
    const createErrors: LinkFormErrors = { ...clientErrors, ...serverErrors };

    const publishedCount = links.filter((link) => link.status === 'Published').length;
    const draftCount = links.filter((link) => link.status === 'Draft').length;
    const inactiveCount = links.filter((link) => link.status === 'Inactive').length;

    function handleCreateChange(patch: Partial<LinkFormValues>) {
        createForm.setData((previous) => ({ ...previous, ...patch }));
    }

    function handleTitleChange(value: string) {
        createForm.setData((previous) => ({
            ...previous,
            title: value,
            slug: slugTouched ? previous.slug : slugify(value),
        }));
    }

    function handleSlugChange(value: string) {
        setSlugTouched(value.trim() !== '');
        createForm.setData('slug', value);
    }

    function submitCreate() {
        const nextErrors = validateLinkForm(createForm.data, { isNew: true, passwordSet: false });
        setClientErrors(nextErrors);

        if (hasErrors(nextErrors)) {
            return;
        }

        createForm.transform((data) => {
            const normalizedTarget = safeUrl(data.target) ?? data.target.trim();

            return {
                type: 'link',
                project_id: data.project_id ? data.project_id : null,
                title: data.title.trim(),
                slug: data.slug.trim(),
                initial_draft: {
                    link: {
                        target: normalizedTarget,
                        protected: false,
                        expires: null,
                        utm: {},
                        redirect_mode: data.redirect_mode,
                        delay_seconds: data.delay_seconds,
                        status_code: data.status_code,
                        open_in_new_tab: data.open_in_new_tab,
                        custom_title: '',
                        custom_message: '',
                        button_label: '',
                        notice_text: '',
                        theme_color: data.theme_color,
                        show_branding: data.show_branding,
                        fallback_url: '',
                        max_clicks: 0,
                        pass_query: data.pass_query,
                        og_title: '',
                        og_desc: '',
                    },
                },
            };
        });

        createForm.post('/links', {
            preserveScroll: true,
            onSuccess: () => {
                createForm.reset();
                createForm.clearErrors();
                setClientErrors({});
                setSlugTouched(false);
            },
        });
    }

    function targetFor(asset: Asset): string | null {
        if (selected && selected.asset.id === asset.id) {
            return selected.draft.link.target;
        }

        return null;
    }

    return (
        <WorkspaceLayout
            title="Links"
            description="Kelola tautan pendek workspace, atur tujuan dan pengalihan, lalu bagikan lewat URL publik atau kode QR."
        >
            <div className="flex flex-wrap items-center gap-2">
                <Stat label="Total" value={links.length} />
                <Stat label="Published" value={publishedCount} />
                <Stat label="Draft" value={draftCount} />
                <Stat label="Inactive" value={inactiveCount} />
            </div>

            <div
                className={`grid items-start gap-6 ${
                    abilities.create ? 'lg:grid-cols-[minmax(0,1fr)_340px]' : 'grid-cols-1'
                }`}
            >
                <section aria-label="Daftar tautan" className="flex flex-col gap-4">
                    {links.length === 0 ? (
                        <EmptyState
                            title="Belum ada tautan"
                            description={
                                abilities.create
                                    ? 'Mulai dengan membuat tautan pendek pertama untuk workspace ini.'
                                    : 'Belum ada tautan yang dapat ditampilkan untuk workspace ini.'
                            }
                        />
                    ) : (
                        <div className="grid items-start gap-4 md:grid-cols-2">
                            {links.map((asset) => (
                                <LinkCatalogCard
                                    key={asset.id}
                                    asset={asset}
                                    target={targetFor(asset)}
                                    publicUrl={`${origin}/s/${asset.slug}`}
                                />
                            ))}
                        </div>
                    )}
                </section>

                {abilities.create ? (
                    <aside className="rounded-2xl border border-line bg-white p-5 shadow-[0_1px_2px_rgba(38,51,42,0.04)] lg:sticky lg:top-24">
                        <div className="mb-4">
                            <h2 className="font-display text-base font-bold text-ink">Buat tautan</h2>
                            <p className="mt-1 text-xs leading-relaxed text-muted">
                                Masukkan URL tujuan. Judul dan slug opsional; pengaturan lanjutan dapat diubah di editor
                                setelah tautan dibuat.
                            </p>
                        </div>
                        <LinkCreateForm
                            idPrefix="create-link"
                            values={createForm.data}
                            errors={createErrors}
                            projects={projects}
                            processing={createForm.processing}
                            onChange={handleCreateChange}
                            onTitleChange={handleTitleChange}
                            onSlugChange={handleSlugChange}
                            onSubmit={submitCreate}
                        />
                    </aside>
                ) : (
                    <aside className="rounded-2xl border border-line bg-white/70 p-4 text-xs leading-relaxed text-muted">
                        Peran Anda tidak memiliki izin <span className="font-mono">create</span>, jadi formulir tautan
                        baru disembunyikan.
                    </aside>
                )}
            </div>
        </WorkspaceLayout>
    );
}

function Stat({ label, value }: { label: string; value: number }) {
    return (
        <div className="flex items-center gap-2 rounded-full border border-line bg-white px-3.5 py-1.5 text-xs">
            <span className="text-muted">{label}</span>
            <span className="font-display text-sm font-bold text-ink">{value}</span>
        </div>
    );
}
