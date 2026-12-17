use laravel::queue::{Queueable, job};
use laravel::str::Uuid;

use crate::services::notification_channels;

#[derive(Queueable)]
pub struct SendChannelAlertJob {
    pub workspace_id: Uuid,
    pub channel: String,
    pub text: String,
}

#[job]
impl SendChannelAlertJob {
    async fn handle(self) -> laravel::Result<()> {
        notification_channels::deliver_channel_alert(self.workspace_id, &self.channel, &self.text).await;

        Ok(())
    }
}
