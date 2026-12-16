use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::str::Uuid;
use laravel::time::Timestamp;

#[model]
pub struct User {
    pub id: Uuid,
    pub email: String,
    pub name: String,
    #[default]
    pub color: String,
    #[default]
    pub is_active: bool,
    #[default]
    pub phone: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(User)]
pub struct UserFactory;

impl UserFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<User> {
        create!(User {
            email: fake.unique().email(),
            name: fake.name(),
        })
    }
}
