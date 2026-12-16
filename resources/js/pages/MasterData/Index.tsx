import { Head, router } from '@inertiajs/react';
import { useEffect, useState } from 'react';

import DatasetCatalog from '../../components/master/DatasetCatalog';
import DatasetCreatePanel from '../../components/master/DatasetCreatePanel';
import DatasetEditor from '../../components/master/DatasetEditor';
import OptionListCatalog from '../../components/master/OptionListCatalog';
import OptionListCreatePanel from '../../components/master/OptionListCreatePanel';
import OptionListEditor from '../../components/master/OptionListEditor';
import Button from '../../components/ui/Button';
import EmptyState from '../../components/ui/EmptyState';
import WorkspaceLayout from '../../layouts/WorkspaceLayout';
import type { MasterDataIndexProps } from '../../types';

type MasterDataTab = 'datasets' | 'options';

const tabClasses =
    'inline-flex h-9 items-center justify-center rounded-lg border px-4 text-sm font-medium transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus';

export default function Index({ datasets, selected, option_lists, projects, tab, abilities }: MasterDataIndexProps) {
    const [activeTab, setActiveTab] = useState<MasterDataTab>(() => (tab === 'options' ? 'options' : 'datasets'));
    const [selectedOptionId, setSelectedOptionId] = useState<string | null>(null);

    useEffect(() => {
        if (tab === 'options' || tab === 'datasets') {
            setActiveTab(tab);
        }
    }, [tab]);

    useEffect(() => {
        if (selectedOptionId && !option_lists.some((optionList) => optionList.id === selectedOptionId)) {
            setSelectedOptionId(null);
        }
    }, [option_lists, selectedOptionId]);

    const selectedOption = option_lists.find((optionList) => optionList.id === selectedOptionId) ?? null;
    const officialCount = option_lists.filter((optionList) => optionList.publication.official).length;

    return (
        <>
            <Head title="Master Data · Nuralink" />

            <WorkspaceLayout
                title="Master Data"
                description="Kelola dataset referensi berversi dan option list workspace, termasuk publikasi resmi lintas proyek."
                actions={
                    <Button
                        type="button"
                        variant="secondary"
                        size="sm"
                        onClick={() => router.reload({ only: ['datasets', 'selected', 'option_lists'] })}
                    >
                        Muat ulang
                    </Button>
                }
            >
                <div className="flex flex-wrap items-center gap-2">
                    <Stat label="Dataset" value={datasets.length} />
                    <Stat label="Option list" value={option_lists.length} />
                    <Stat label="Option list resmi" value={officialCount} />
                </div>

                <div role="tablist" aria-label="Tab master data" className="flex flex-wrap items-center gap-2">
                    <button
                        type="button"
                        role="tab"
                        id="master-data-tab-datasets"
                        aria-selected={activeTab === 'datasets'}
                        aria-controls="master-data-panel-datasets"
                        onClick={() => setActiveTab('datasets')}
                        className={`${tabClasses} ${
                            activeTab === 'datasets'
                                ? 'border-primary bg-primary text-white shadow-sm'
                                : 'border-line bg-white text-ink hover:border-focus hover:bg-canvas'
                        }`}
                    >
                        Datasets
                    </button>
                    <button
                        type="button"
                        role="tab"
                        id="master-data-tab-options"
                        aria-selected={activeTab === 'options'}
                        aria-controls="master-data-panel-options"
                        onClick={() => setActiveTab('options')}
                        className={`${tabClasses} ${
                            activeTab === 'options'
                                ? 'border-primary bg-primary text-white shadow-sm'
                                : 'border-line bg-white text-ink hover:border-focus hover:bg-canvas'
                        }`}
                    >
                        Options
                    </button>
                </div>

                {activeTab === 'datasets' ? (
                    <div
                        id="master-data-panel-datasets"
                        role="tabpanel"
                        aria-labelledby="master-data-tab-datasets"
                        className="grid items-start gap-6 lg:grid-cols-[minmax(0,340px)_minmax(0,1fr)]"
                    >
                        <DatasetCatalog
                            datasets={datasets}
                            selectedId={selected?.dataset.id ?? null}
                            canCreate={abilities.create}
                        />

                        <div className="min-w-0">
                            {selected ? (
                                <DatasetEditor
                                    key={`${selected.dataset.id}:${selected.dataset.version}`}
                                    detail={selected}
                                    abilities={abilities}
                                />
                            ) : abilities.create ? (
                                <DatasetCreatePanel projects={projects} />
                            ) : (
                                <EmptyState
                                    title="Pilih dataset"
                                    description="Pilih dataset di kiri untuk membuka detail. Peran Anda tidak memiliki izin create untuk membuat dataset baru."
                                />
                            )}
                        </div>
                    </div>
                ) : (
                    <div
                        id="master-data-panel-options"
                        role="tabpanel"
                        aria-labelledby="master-data-tab-options"
                        className="grid items-start gap-6 lg:grid-cols-[minmax(0,380px)_minmax(0,1fr)]"
                    >
                        <OptionListCatalog
                            optionLists={option_lists}
                            projects={projects}
                            selectedId={selectedOption?.id ?? null}
                            abilities={abilities}
                            onSelect={(id) => setSelectedOptionId(id)}
                            onPublish={(id) => {
                                setSelectedOptionId(id);
                                window.setTimeout(() => {
                                    document
                                        .getElementById('option-list-publication-panel')
                                        ?.scrollIntoView({ behavior: 'smooth', block: 'start' });
                                }, 80);
                            }}
                            onCreateNew={() => setSelectedOptionId(null)}
                        />

                        <div className="min-w-0">
                            {selectedOption ? (
                                <OptionListEditor
                                    key={`${selectedOption.id}:${selectedOption.updated_at}`}
                                    list={selectedOption}
                                    projects={projects}
                                    abilities={abilities}
                                />
                            ) : abilities.create ? (
                                <OptionListCreatePanel projects={projects} />
                            ) : (
                                <EmptyState
                                    title="Pilih option list"
                                    description="Pilih option list di kiri untuk membuka detail. Peran Anda tidak memiliki izin create untuk membuat option list baru."
                                />
                            )}
                        </div>
                    </div>
                )}
            </WorkspaceLayout>
        </>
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
