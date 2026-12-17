use laravel::queue::{Queueable, job};
use laravel::str::Uuid;

use crate::services::notifications;

#[derive(Queueable)]
pub struct SendOutboxEmailJob {
    pub outbox_id: Uuid,
}

#[job]
impl SendOutboxEmailJob {
    async fn handle(self) -> laravel::Result<()> {
        notifications::send_outbox_item(self.outbox_id).await?;

        Ok(())
    }
}
