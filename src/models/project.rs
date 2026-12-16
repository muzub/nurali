use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::str::Uuid;
use laravel::time::Timestamp;

#[model]
pub struct Project {
    pub id: Uuid,
    pub workspace_id: Uuid,
    pub name: String,
    #[default]
    pub description: String,
    #[default]
    pub color: String,
    #[default]
    pub is_archived: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(Project)]
pub struct ProjectFactory;

impl ProjectFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Project> {
        create!(Project {
            workspace_id: laravel::str::uuid7(),
            name: fake.sentence(),
        })
    }

    pub fn for_workspace(self, workspace_id: Uuid) -> Self {
        self.state(move |project, _| project.workspace_id(workspace_id))
    }

    pub fn archived(self) -> Self {
        self.state(|project, _| project.is_archived(true))
    }
}
