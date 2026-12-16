import type { OptionList, OptionListPublication } from '../types/masterData';

export function canUseOptionList(
    projectId: string | null | undefined,
    publication: OptionListPublication | null | undefined,
): boolean {
    if (!projectId || !publication) {
        return false;
    }

    return (
        Boolean(publication.official) && Array.isArray(publication.projects) && publication.projects.includes(projectId)
    );
}

export function matchesOptionList(list: Pick<OptionList, 'name' | 'publication'>, query: string): boolean {
    const needle = query.trim().toLowerCase();

    if (needle === '') {
        return true;
    }

    if (list.name.toLowerCase().includes(needle)) {
        return true;
    }

    return (list.publication?.aliases ?? []).some((alias) => alias.toLowerCase().includes(needle));
}
