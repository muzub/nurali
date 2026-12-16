use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("workspaces", |table| {
            table.text("google_auth_allowed_domain").default("");
            table.text("google_oauth_client_id").default("");
            table.text("google_oauth_client_secret_enc").default("");
            table.text("google_oauth_redirect_uri").default("");
        })
        .await
}
