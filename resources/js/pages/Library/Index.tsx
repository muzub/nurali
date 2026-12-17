import { Head, router } from '@inertiajs/react';
import { useMemo, useState } from 'react';

import LibraryAssetCard from '../../components/library/LibraryAssetCard';
import LibraryUploadPanel from '../../components/library/LibraryUploadPanel';
import Button from '../../components/ui/Button';
import EmptyState from '../../components/ui/EmptyState';
import { TextField } from '../../components/ui/Field';
import WorkspaceLayout from '../../layouts/WorkspaceLayout';
import { formatBytes } from '../../lib/reportExport';
import type { LibraryIndexProps } from '../../types';

export default function Index({ assets, abilities, max_size_bytes }: LibraryIndexProps) {
    const [search, setSearch] = useState('');

    const query = search.trim().toLowerCase();

    const totalSize = useMemo(
        () =>
            assets.reduce(
                (sum, asset) =>
                    sum + (Number.isFinite(asset.size_bytes) && asset.size_bytes > 0 ? asset.size_bytes : 0),
                0,
            ),
        [assets],
    );

    const filteredAssets = useMemo(() => {
        if (query === '') {
            return assets;
        }

        return assets.filter((asset) => {
            const name = (asset.name || '').toLowerCase();
            const mime = (asset.mime_type || '').toLowerCase();

            return name.includes(query) || mime.includes(query);
        });
    }, [assets, query]);

    return (
        <>
            <Head title="Library · Nuralink" />

            <WorkspaceLayout
                title="Library"
                description="Simpan, cari, dan unduh file workspace seperti gambar, dokumen, dan spreadsheet di satu tempat."
                actions={
                    <Button
                        type="button"
                        variant="secondary"
                        size="sm"
                        onClick={() => router.reload({ only: ['assets'] })}
                    >
                        Muat ulang
                    </Button>
                }
            >
                {abilities.upload ? <LibraryUploadPanel maxSizeBytes={max_size_bytes} /> : null}

                <section
                    aria-label="Pencarian dan ringkasan file"
                    className="flex flex-col gap-3 rounded-2xl border border-line bg-white p-4 shadow-[0_1px_2px_rgba(38,51,42,0.04)] sm:flex-row sm:items-end sm:justify-between"
                >
                    <div className="w-full sm:max-w-md">
                        <TextField
                            id="library-search"
                            label="Cari file"
                            type="search"
                            placeholder="Cari berdasarkan nama atau tipe MIME…"
                            value={search}
                            onChange={(event) => setSearch(event.target.value)}
                            autoComplete="off"
                        />
                    </div>

                    <div className="flex flex-wrap items-center gap-2">
                        <Stat label="File" value={assets.length} />
                        <Stat label="Total ukuran" value={formatBytes(totalSize)} />
                        {query !== '' ? <Stat label="Cocok" value={filteredAssets.length} /> : null}
                    </div>
                </section>

                {assets.length === 0 ? (
                    <EmptyState
                        title="Belum ada file di library."
                        description={
                            abilities.upload
                                ? 'Unggah file pertama melalui panel di atas untuk mulai mengisi library workspace.'
                                : 'File yang diunggah ke library workspace akan tampil di sini.'
                        }
                    />
                ) : filteredAssets.length === 0 ? (
                    <EmptyState
                        title="Tidak ada file yang cocok dengan pencarian."
                        description="Coba kata kunci lain atau reset pencarian untuk melihat semua file."
                        action={
                            <Button type="button" variant="secondary" size="sm" onClick={() => setSearch('')}>
                                Reset pencarian
                            </Button>
                        }
                    />
                ) : (
                    <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
                        {filteredAssets.map((asset) => (
                            <LibraryAssetCard key={asset.id} asset={asset} canDelete={abilities.delete} />
                        ))}
                    </div>
                )}
            </WorkspaceLayout>
        </>
    );
}

function Stat({ label, value }: { label: string; value: number | string }) {
    return (
        <div className="flex items-center gap-2 rounded-full border border-line bg-white px-3.5 py-1.5 text-xs">
            <span className="text-muted">{label}</span>
            <span className="font-display text-sm font-bold text-ink">{value}</span>
        </div>
    );
}
