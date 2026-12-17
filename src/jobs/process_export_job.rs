use laravel::queue::{Queueable, job};
use laravel::str::Uuid;

use crate::services::reports;

#[derive(Queueable)]
pub struct ProcessExportJob {
    pub job_id: Uuid,
}

#[job]
impl ProcessExportJob {
    async fn handle(self) -> laravel::Result<()> {
        reports::process_export_job(self.job_id).await?;

        Ok(())
    }
}
