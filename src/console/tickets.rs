use laravel::console::{Console, command};

use crate::services::ticket_sla;

#[command("tickets:sla-alerts")]
async fn sla_alerts(console: &mut Console) -> laravel::Result<()> {
    let count = ticket_sla::dispatch_due_sla_alerts().await?;
    console.line(format!("SLA alerts dispatched: {count}"));

    Ok(())
}
