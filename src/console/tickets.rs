use laravel::console::{Console, command};

use crate::services::discussion;
use crate::services::ticket_sla;

#[command("tickets:sla-alerts")]
async fn sla_alerts(console: &mut Console) -> laravel::Result<()> {
    let count = ticket_sla::dispatch_due_sla_alerts().await?;
    console.line(format!("SLA alerts dispatched: {count}"));

    Ok(())
}

#[command("discussion:cleanup-attachments")]
async fn cleanup_discussion_attachments(console: &mut Console) -> laravel::Result<()> {
    let count = discussion::cleanup_orphan_attachments().await?;
    console.line(format!("Orphan discussion attachments removed: {count}"));

    Ok(())
}
