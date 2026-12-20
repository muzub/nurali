mod backup;
mod inspire;
mod tickets;

use laravel::schedule::{self, Schedule};

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("inspire").hourly();
    schedule.command("tickets:sla-alerts").every_five_minutes();
    schedule.command("discussion:cleanup-attachments").hourly();
    schedule.command("trash:sweep").every_five_minutes();
    schedule.command("files:cleanup-orphans").hourly();
    schedule.command("reports:cleanup-exports").hourly();
    schedule.command("microsites:cleanup-media").hourly();
}
