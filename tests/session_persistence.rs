mod support;

use app::http::handlers::projects;
use app::seeders::{DEMO_ADMIN_ID, DEMO_WORKSPACE_ID};
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use support::{demo_id, principal, seed_demo};

fn app_with_database_sessions() -> Application {
    app::testing::configure()
        .with_env("SESSION_DRIVER", "database")
        .create()
}

#[laravel::test(app = app_with_database_sessions)]
async fn database_sessions_persist_uuid_user_id_and_authenticate_across_requests(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let admin_id = demo_id(DEMO_ADMIN_ID);

    let login = app
        .post("/login")
        .form([("email", "admin@nuralink.test"), ("password", "password")])
        .await;
    login.assert_redirect_to(route!(projects::index)?);
    login.assert_authenticated_as(&admin);

    let stored: Option<Uuid> = db::query!("SELECT user_id FROM sessions WHERE user_id = {admin_id} LIMIT 1")
        .select_one_as::<Uuid>()
        .await?;
    assert_eq!(stored, Some(admin_id));

    app.get("/projects")
        .with_cookies_from(&login)
        .await
        .assert_ok()
        .assert_authenticated_as(&admin);

    Ok(())
}
