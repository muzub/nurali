mod support;

use app::http::handlers::projects;
use app::seeders::{DEMO_ADMIN_ID, DEMO_WORKSPACE_ID};
use laravel::testing::prelude::*;
use support::{principal, seed_demo};

#[laravel::test]
async fn seeded_admin_can_log_in_with_normalized_email(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;

    app.post("/login")
        .form([("email", " Admin@Nuralink.test "), ("password", "password")])
        .await
        .assert_redirect_to(route!(projects::index)?)
        .assert_authenticated_as(&admin);

    Ok(())
}

#[laravel::test]
async fn invalid_credentials_are_rejected(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;

    app.post("/login")
        .from("/login")
        .form([("email", "admin@nuralink.test"), ("password", "wrong-password")])
        .await
        .assert_redirect_back_with_errors(&["email"]);

    Ok(())
}
