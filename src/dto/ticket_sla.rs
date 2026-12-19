use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TicketSlaDto {
    pub target_hours: i64,
    pub elapsed_minutes: i64,
    pub mode: String,
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub due_at: Option<Timestamp>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ServiceCalendarDto {
    pub enabled: bool,
    pub timezone: String,
    pub weekdays: Vec<i64>,
    pub opens: String,
    pub closes: String,
    pub holidays: Vec<String>,
}

impl Default for ServiceCalendarDto {
    fn default() -> Self {
        Self {
            enabled: false,
            timezone: "Asia/Jakarta".to_owned(),
            weekdays: vec![1, 2, 3, 4, 5],
            opens: "08:00".to_owned(),
            closes: "17:00".to_owned(),
            holidays: Vec::new(),
        }
    }
}

impl ServiceCalendarDto {
    pub fn default_for_timezone(timezone: &str) -> Self {
        let trimmed = timezone.trim();
        Self {
            timezone: if trimmed.is_empty() {
                "Asia/Jakarta".to_owned()
            } else {
                trimmed.to_owned()
            },
            ..Self::default()
        }
    }
}
