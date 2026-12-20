import { Head, router } from '@inertiajs/react';
import { useEffect, useMemo, useState } from 'react';

import LibraryAssetCard from '../../components/library/LibraryAssetCard';
import LibraryUploadPanel from '../../components/library/LibraryUploadPanel';
import Button from '../../components/ui/Button';
import EmptyState from '../../components/ui/EmptyState';
import { TextField } from '../../components/ui/Field';
import WorkspaceLayout from '../../layouts/WorkspaceLayout';
import { formatBytes } from '../../lib/reportExport';
import type { LibraryAsset, LibraryIndexProps, LibraryShareTargets } from '../../types';

const EMPTY_TARGETS: LibraryShareTargets = { users: [], roles: [], projects: [] };

export default function Index({ assets, abilities, max_size_bytes, share_targets = EMPTY_TARGETS }: LibraryIndexProps) {
    const [search, setSearch] = useState('');
    const [libraryAssets, setLibraryAssets] = useState<LibraryAsset[]>(assets);

    useEffect(() => {
        setLibraryAssets(assets);
    }, [assets]);

    const query = search.trim().toLowerCase();

    const totalSize = useMemo(
        () =>
            libraryAssets.reduce(
                (sum, asset) =>
                    sum + (Number.isFinite(asset.size_bytes) && asset.size_bytes > 0 ? asset.size_bytes : 0),
                0,
            ),
        [libraryAssets],
    );

    const filteredAssets = useMemo(() => {
        if (query === '') {
            return libraryAssets;
        }

        return libraryAssets.filter((asset) => {
            const haystack = [
                asset.name,
                asset.original_name,
                asset.description,
                asset.folder,
                asset.mime_type,
                ...(asset.tags ?? []),
            ]
                .join(' ')
                .toLowerCase();

            return haystack.includes(query);
        });
    }, [libraryAssets, query]);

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
                    className="flex flex-col gap-3 card-surface p-5 sm:flex-row sm:items-end sm:justify-between"
                >
                    <div className="w-full sm:max-w-md">
                        <TextField
                            id="library-search"
                            label="Cari file"
                            type="search"
                            placeholder="Cari nama, deskripsi, folder, tag, atau tipe MIME…"
                            value={search}
                            onChange={(event) => setSearch(event.target.value)}
                            autoComplete="off"
                        />
                    </div>

                    <div className="flex flex-wrap items-center gap-2">
                        <Stat label="File" value={libraryAssets.length} />
                        <Stat label="Total ukuran" value={formatBytes(totalSize)} />
                        {query !== '' ? <Stat label="Cocok" value={filteredAssets.length} /> : null}
                    </div>
                </section>

                {libraryAssets.length === 0 ? (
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
                            <LibraryAssetCard
                                key={asset.id}
                                asset={asset}
                                canDelete={abilities.delete}
                                canShare={abilities.share}
                                shareTargets={share_targets}
                                onAssetUpdated={(updated) => {
                                    setLibraryAssets((current) =>
                                        current.map((item) => (item.id === updated.id ? updated : item)),
                                    );
                                }}
                                onRefreshAssets={() => {
                                    router.reload({ only: ['assets', 'share_targets'] });
                                }}
                            />
                        ))}
                    </div>
                )}
            </WorkspaceLayout>
        </>
    );
}

function Stat({ label, value }: { label: string; value: number | string }) {
    return (
        <div className="chip">
            <span className="text-muted">{label}</span>
            <span className="text-[13px] font-semibold text-ink">{value}</span>
        </div>
    );
}
