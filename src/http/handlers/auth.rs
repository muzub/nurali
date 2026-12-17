use laravel::auth::{Auth, Passwords};
use laravel::hash::Password;
use laravel::inertia::{self, Inertia, Page, props};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::ValidRequest;

use crate::auth::Principal;
use crate::dto::auth_security::{ForgotPasswordRequest, ResetLink, ResetPasswordRequest};
use crate::http::handlers::projects;
use crate::services::auth_security;
use crate::support::AppError;

#[laravel::input]
#[validate(anyone)]
pub struct LoginRequest {
    #[transform(lowercase)]
    #[validate(required, email)]
    pub email: String,
    #[validate(required)]
    pub password: Password,
}

#[laravel::auth::page(login)]
pub async fn show_login() -> Page {
    inertia::render("Auth/Login", props! {})
}

pub async fn login(auth: Auth<Principal>, login: ValidRequest<LoginRequest>) -> laravel::Result<Redirect> {
    let limit = Limit::per_minute(5);
    let key = format!("login:{}|{}", login.email.to_lowercase(), login.request().ip());

    rate_limit::check(&key, limit).await??;

    if let Err(error) = auth.attempt(&login.email, &login.password).await {
        rate_limit::hit(&key, limit).await?;
        return Err(error);
    }

    rate_limit::clear(&key).await?;

    Ok(Redirect::intended(projects::index, ()))
}

pub async fn logout(auth: Auth<Principal>, inertia: Inertia) -> laravel::Result<Redirect> {
    auth.logout().await?;
    inertia.clear_history();

    Ok(Redirect::to("/login"))
}

pub async fn show_forgot_password() -> Page {
    inertia::render("Auth/ForgotPassword", props! {})
}

pub async fn send_reset_link(
    passwords: Passwords<Principal>,
    input: ValidRequest<ForgotPasswordRequest>,
) -> laravel::Result<Redirect> {
    let key = format!("forgot-password:{}", input.request().ip());
    match rate_limit::attempt(&key, Limit::per_minute(5)).await {
        Ok(Ok(_)) => {}
        Ok(Err(_)) | Err(_) => return Err(AppError::RateLimited.into()),
    }

    passwords.send_reset_link(&input.email).await?;

    inertia::flash("toast", "Jika email terdaftar, tautan reset password telah dikirim.")?;

    Ok(Redirect::to("/forgot-password"))
}

#[laravel::auth::page(reset_password)]
pub async fn show_reset_password(Params(token): Params<String>, Query(ResetLink { email }): Query<ResetLink>) -> Page {
    inertia::render("Auth/ResetPassword", props! { "token" => token, "email" => email })
}

pub async fn reset_password(
    passwords: Passwords<Principal>,
    Valid(form): Valid<ResetPasswordRequest>,
) -> laravel::Result<Redirect> {
    let user = passwords.reset(&form.email, &form.token, &form.password).await?;
    auth_security::revoke_sessions_for_user(user.user.id).await?;

    inertia::flash("toast", "Password berhasil direset. Silakan masuk.")?;

    Ok(Redirect::to("/login"))
}
