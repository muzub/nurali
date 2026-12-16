import { Head } from '@inertiajs/react';

import LinkCatalog from '../../components/links/LinkCatalog';
import LinkEditor from '../../components/links/LinkEditor';
import type { LinksIndexProps } from '../../types';

export default function Index({ links, selected, projects, abilities }: LinksIndexProps) {
    if (selected) {
        const title = selected.asset.title.trim() || selected.asset.slug.trim() || 'Tautan';

        return (
            <>
                <Head title={`${title} · Links · Nuralink`} />
                <LinkEditor key={selected.asset.id} detail={selected} abilities={abilities} />
            </>
        );
    }

    return (
        <>
            <Head title="Links · Nuralink" />
            <LinkCatalog links={links} selected={selected} projects={projects} abilities={abilities} />
        </>
    );
}
