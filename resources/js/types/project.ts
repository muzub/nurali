// Mirrors `app::dto::projects::ProjectDto` in src/dto/projects.rs.
export interface Project {
    id: string;
    workspace_id: string;
    name: string;
    description: string;
    color: string;
    is_archived: boolean;
    created_at: string;
    updated_at: string;
}

// Mirrors `app::dto::projects::ProjectAbilitiesDto`.
export interface ProjectAbilities {
    create: boolean;
    update: boolean;
    archive: boolean;
}

// Page props rendered by `Projects/Index` via `inertia::render`.
export interface ProjectsIndexProps {
    projects: Project[];
    abilities: ProjectAbilities;
    [key: string]: unknown;
}
