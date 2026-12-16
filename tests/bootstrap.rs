use app::http::handlers::projects;
use app::seeders::{BootstrapInput, bootstrap};
use laravel::db;
use laravel::testing::prelude::*;

fn valid_input() -> BootstrapInput {
    BootstrapInput {
        workspace_name: "Nuralink Produksi".to_owned(),
        workspace_slug: String::new(),
        admin_name: "Admin Produksi".to_owned(),
        admin_email: "Admin@Example.test".to_owned(),
        admin_password: "strong-password".to_owned(),
    }
}

#[laravel::test]
async fn production_bootstrap_creates_only_roles_workspace_and_super_admin(app: Application) -> laravel::Result<()> {
    bootstrap(valid_input()).await?;

    app.assert_database_count("roles", 5).await;
    app.assert_database_count("role_permissions", 38).await;
    app.assert_database_count("workspaces", 1).await;
    app.assert_database_count("users", 1).await;
    app.assert_database_count("memberships", 1).await;
    app.assert_database_count("projects", 0).await;
    app.assert_database_count("project_memberships", 0).await;
    app.assert_database_count("api_tokens", 0).await;

    app.assert_database_has(
        "workspaces",
        json!({
            "name": "Nuralink Produksi",
            "slug": "nuralink-produksi",
            "default_role_id": "content_editor",
            "timezone": "Asia/Jakarta",
        }),
    )
    .await;
    app.assert_database_has(
        "users",
        json!({
            "email": "admin@example.test",
            "name": "Admin Produksi",
            "is_active": true,
        }),
    )
    .await;
    app.assert_database_has(
        "memberships",
        json!({
            "role_id": "super_admin",
            "is_active": true,
        }),
    )
    .await;
    app.assert_database_missing("users", json!({ "email": "admin@nuralink.test" }))
        .await;
    app.assert_database_missing("users", json!({ "email": "editor@nuralink.test" }))
        .await;

    app.post("/login")
        .form([("email", "admin@example.test"), ("password", "strong-password")])
        .await
        .assert_redirect_to(route!(projects::index)?)
        .assert_authenticated();

    Ok(())
}

#[laravel::test]
async fn production_bootstrap_is_idempotent_and_keeps_existing_password(app: Application) -> laravel::Result<()> {
    bootstrap(valid_input()).await?;

    let mut second = valid_input();
    second.admin_password = "another-password".to_owned();
    bootstrap(second).await?;

    app.assert_database_count("workspaces", 1).await;
    app.assert_database_count("users", 1).await;
    app.assert_database_count("memberships", 1).await;
    app.assert_database_has("workspaces", json!({ "name": "Nuralink Produksi" }))
        .await;

    app.post("/login")
        .form([("email", "admin@example.test"), ("password", "strong-password")])
        .await
        .assert_redirect_to(route!(projects::index)?)
        .assert_authenticated();

    app.post("/login")
        .form([("email", "admin@example.test"), ("password", "another-password")])
        .await
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn production_bootstrap_promotes_existing_user_and_sets_missing_password(
    app: Application,
) -> laravel::Result<()> {
    let user_id = laravel::str::uuid7();
    let email = "existing@example.test";
    db::query!(
        "INSERT INTO users (id, email, name, color, is_active, phone, created_at, updated_at)
         VALUES ({user_id}, {email}, 'Existing User', '#10b981', true, '', now(), now())"
    )
    .insert()
    .await?;

    let mut input = valid_input();
    input.admin_email = "existing@example.test".to_owned();
    bootstrap(input).await?;

    app.assert_database_count("users", 1).await;
    app.assert_database_count("workspaces", 1).await;
    app.assert_database_count("memberships", 1).await;
    app.assert_database_has("memberships", json!({ "role_id": "super_admin", "is_active": true }))
        .await;

    let credentials: Option<i64> =
        db::query!("SELECT count(*) AS count FROM password_credentials WHERE user_id = {user_id}")
            .scalar::<i64>()
            .await?;
    assert_eq!(credentials, Some(1));

    app.post("/login")
        .form([("email", "existing@example.test"), ("password", "strong-password")])
        .await
        .assert_redirect_to(route!(projects::index)?)
        .assert_authenticated();

    Ok(())
}

#[laravel::test]
async fn production_bootstrap_rejects_invalid_input_without_writing_rows(app: Application) -> laravel::Result<()> {
    let cases = [
        BootstrapInput {
            admin_email: "not-an-email".to_owned(),
            ..valid_input()
        },
        BootstrapInput {
            admin_password: "short".to_owned(),
            ..valid_input()
        },
        BootstrapInput {
            admin_name: "   ".to_owned(),
            ..valid_input()
        },
        BootstrapInput {
            workspace_name: "   ".to_owned(),
            ..valid_input()
        },
        BootstrapInput {
            admin_password: "x".repeat(73),
            ..valid_input()
        },
    ];

    for input in cases {
        assert!(bootstrap(input).await.is_err());
    }

    app.assert_database_count("roles", 0).await;
    app.assert_database_count("workspaces", 0).await;
    app.assert_database_count("users", 0).await;

    Ok(())
}
