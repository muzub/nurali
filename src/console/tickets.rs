use laravel::console::{Console, command};

use crate::services::discussion;
use crate::services::microsite_media;
use crate::services::recycle_bin;
use crate::services::reports;
use crate::services::submission_files;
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

#[command("reports:cleanup-exports")]
async fn cleanup_report_exports(console: &mut Console) -> laravel::Result<()> {
    let count = reports::cleanup_expired_exports().await?;
    console.line(format!("Expired report artifacts removed: {count}"));

    Ok(())
}

#[command("microsites:cleanup-media")]
async fn cleanup_microsite_media(console: &mut Console) -> laravel::Result<()> {
    let count = microsite_media::cleanup_media_files().await?;
    console.line(format!("Microsite media files removed: {count}"));

    Ok(())
}

#[command("files:cleanup-orphans")]
async fn cleanup_submission_files(console: &mut Console) -> laravel::Result<()> {
    let count = submission_files::cleanup_orphan_files().await?;
    console.line(format!("Orphan submission files removed: {count}"));

    Ok(())
}

#[command("trash:sweep")]
async fn sweep_expired_trash(console: &mut Console) -> laravel::Result<()> {
    let outcome = recycle_bin::sweep_expired_trash().await?;
    console.line(format!(
        "Trash sweep removed {} assets and {} datasets",
        outcome.assets, outcome.datasets
    ));

    Ok(())
}
