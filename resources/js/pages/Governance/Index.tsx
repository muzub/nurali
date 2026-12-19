import { Head } from '@inertiajs/react';

import FactoryResetPanel from '../../components/governance/FactoryResetPanel';
import SnapshotPanel from '../../components/governance/SnapshotPanel';
import StagingImportPanel from '../../components/governance/StagingImportPanel';
import WorkspaceLayout from '../../layouts/WorkspaceLayout';
import type { GovernanceIndexProps, Project } from '../../types';

export default function Index({
    can_import: canImportProp,
    can_view_snapshots: canViewSnapshotsProp,
    can_manage_snapshots: canManageSnapshotsProp,
    can_factory_reset: canFactoryResetProp,
    snapshot_status: snapshotStatusProp,
    projects: projectsProp,
}: GovernanceIndexProps) {
    const canImport = canImportProp === true;
    const canViewSnapshots = canViewSnapshotsProp === true;
    const canManageSnapshots = canManageSnapshotsProp === true;
    const canFactoryReset = canFactoryResetProp === true;
    const projects: Project[] = Array.isArray(projectsProp) ? projectsProp : [];

    return (
        <>
            <Head title="Governance — Nuralink" />
            <WorkspaceLayout
                title="Governance"
                description="Operasional workspace: impor massal data, snapshot & ekspor terenkripsi, dan reset pabrik."
            >
                <div className="flex flex-col gap-6">
                    {canImport ? <StagingImportPanel projects={projects} /> : null}
                    {canViewSnapshots ? (
                        <SnapshotPanel
                            status={snapshotStatusProp ?? null}
                            canView={canViewSnapshots}
                            canManage={canManageSnapshots}
                        />
                    ) : null}
                    {canFactoryReset ? <FactoryResetPanel /> : null}
                    {!canImport && !canViewSnapshots && !canFactoryReset ? (
                        <div className="alert alert-warning">Anda tidak memiliki akses ke fitur governance.</div>
                    ) : null}
                </div>
            </WorkspaceLayout>
        </>
    );
}
