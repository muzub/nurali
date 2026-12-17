use laravel::auth::RequestGuard;
use laravel::container::{Inject, singleton};
use laravel::db;
use laravel::prelude::*;
use laravel::str::Uuid;
use sha2::{Digest, Sha256};

use crate::auth::{NuralinkUsers, Principal};

/// Stateless bearer-token guard for `/api/v1`. Tokens are stored as SHA-256 hex digests and are
/// scoped to one workspace; the resolved [`Principal`] is identical to the session-backed one.
#[singleton]
pub struct ApiTokens {
    #[inject]
    users: Inject<NuralinkUsers>,
}

#[derive(db::FromRow)]
struct TokenRow {
    id: Uuid,
    user_id: Uuid,
    workspace_id: Uuid,
}

impl RequestGuard for ApiTokens {
    type User = Principal;

    async fn user(&self, request: &mut Request) -> laravel::Result<Option<Principal>> {
        let Some(token) = request.bearer_token().map(str::trim).filter(|token| !token.is_empty()) else {
            return Ok(None);
        };

        let token_hash = hex::encode(Sha256::digest(token.as_bytes()));

        let row: Option<TokenRow> = db::query!(
            "SELECT id, user_id, workspace_id FROM api_tokens
             WHERE token_hash = {token_hash} AND revoked_at IS NULL
               AND (expires_at IS NULL OR expires_at > now())"
        )
        .select_one_as()
        .await?;

        let Some(row) = row else {
            return Ok(None);
        };

        let principal = self.users.find_in_workspace(row.user_id, row.workspace_id).await?;
        if principal.is_some() {
            let token_id = row.id;
            let _ = db::query!("UPDATE api_tokens SET last_used_at = now() WHERE id = {token_id}")
                .update()
                .await;
        }

        Ok(principal)
    }
}
