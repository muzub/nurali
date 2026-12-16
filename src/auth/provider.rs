use laravel::auth::UserProvider;
use laravel::container::singleton;
use laravel::db;
use laravel::hash::PasswordHash;
use laravel::str::Uuid;

use crate::auth::Principal;
use crate::models::User;

#[singleton]
async fn nuralink_users() -> laravel::Result<NuralinkUsers> {
    Ok(NuralinkUsers)
}

pub struct NuralinkUsers;

#[derive(db::FromRow)]
struct MembershipRow {
    workspace_id: Uuid,
    role_id: String,
}

impl NuralinkUsers {
    pub async fn find_in_workspace(&self, user_id: Uuid, workspace_id: Uuid) -> laravel::Result<Option<Principal>> {
        self.load(user_id, Some(workspace_id)).await
    }

    async fn load(&self, user_id: Uuid, workspace_id: Option<Uuid>) -> laravel::Result<Option<Principal>> {
        let Some(user) = User::query()
            .filter(User::id.eq(user_id))
            .filter(User::is_active.eq(true))
            .first()
            .await?
        else {
            return Ok(None);
        };

        let membership = match workspace_id {
            Some(workspace_id) => {
                db::query!(
                    "SELECT workspace_id, role_id FROM memberships
                     WHERE user_id = {user_id} AND workspace_id = {workspace_id} AND is_active = true"
                )
                .select_one_as::<MembershipRow>()
                .await?
            }
            None => {
                db::query!(
                    "SELECT workspace_id, role_id FROM memberships
                     WHERE user_id = {user_id} AND is_active = true
                     ORDER BY joined_at ASC, workspace_id ASC LIMIT 1"
                )
                .select_one_as::<MembershipRow>()
                .await?
            }
        };
        let Some(membership) = membership else {
            return Ok(None);
        };

        let workspace_id = membership.workspace_id;
        let role_id = membership.role_id;

        let workspace_name: Option<String> = db::query!("SELECT name FROM workspaces WHERE id = {workspace_id}")
            .select_one_as()
            .await?;
        let Some(workspace_name) = workspace_name else {
            return Ok(None);
        };

        let permissions: Vec<String> =
            db::query!("SELECT permission FROM role_permissions WHERE role_id = {role_id} ORDER BY permission")
                .select_as::<String>()
                .await?;

        let assigned_project_ids: Vec<Uuid> = db::query!(
            "SELECT project_id FROM project_memberships
             WHERE workspace_id = {workspace_id} AND user_id = {user_id}
             ORDER BY project_id"
        )
        .select_as::<Uuid>()
        .await?;

        let password_hash: Option<String> =
            db::query!("SELECT password_hash FROM password_credentials WHERE user_id = {user_id}")
                .select_one_as()
                .await?;

        Ok(Some(Principal {
            user,
            workspace_id,
            workspace_name,
            role_id,
            permissions,
            assigned_project_ids,
            password: password_hash.map(PasswordHash::from),
            remember_token: None,
        }))
    }
}

impl UserProvider for NuralinkUsers {
    type User = Principal;

    async fn find(&self, id: &Uuid) -> laravel::Result<Option<Principal>> {
        self.load(*id, None).await
    }

    async fn find_for_login(&self, login: &str) -> laravel::Result<Option<Principal>> {
        let email = login.trim().to_lowercase();
        let user_id: Option<Uuid> =
            db::query!("SELECT id FROM users WHERE lower(email) = {email} AND is_active = true")
                .select_one_as()
                .await?;

        let Some(user_id) = user_id else {
            return Ok(None);
        };

        self.load(user_id, None).await
    }

    async fn update_password(&self, user: &Principal, password: &PasswordHash) -> laravel::Result<()> {
        let user_id = user.user.id;
        let password_hash = password.as_str();

        db::query!(
            "UPDATE password_credentials SET password_hash = {password_hash}, updated_at = now()
             WHERE user_id = {user_id}"
        )
        .update()
        .await?;

        Ok(())
    }

    async fn update_remember_token(&self, _user: &Principal, _token: &str) -> laravel::Result<()> {
        Ok(())
    }
}
