use crate::auth::{AuthUser, PERM_CREATE, PERM_EDIT, PERM_PUBLISH, PERM_RESPONSES};
use crate::dto::page_templates::{PageTemplateCatalogDto, PageTemplateDto, PageTemplateSettingsDto};
use crate::dto::pages::{ChoiceDto, FieldDto, ReviewCriterionDto};
use crate::services::workspace_settings;
use crate::support::AppError;

fn text_field(id: &str, label: &str, required: bool) -> FieldDto {
    FieldDto {
        id: id.to_owned(),
        field_type: "short".to_owned(),
        label: label.to_owned(),
        required,
        ..FieldDto::default()
    }
}

fn typed_field(id: &str, field_type: &str, label: &str, required: bool) -> FieldDto {
    FieldDto {
        id: id.to_owned(),
        field_type: field_type.to_owned(),
        label: label.to_owned(),
        required,
        ..FieldDto::default()
    }
}

fn options_field(id: &str, field_type: &str, label: &str, required: bool, options: &[(&str, &str)]) -> FieldDto {
    FieldDto {
        id: id.to_owned(),
        field_type: field_type.to_owned(),
        label: label.to_owned(),
        required,
        options: options
            .iter()
            .map(|(option_id, option_label)| ChoiceDto {
                id: (*option_id).to_owned(),
                label: (*option_label).to_owned(),
            })
            .collect(),
        ..FieldDto::default()
    }
}

fn criterion(id: &str, label: &str, field_ids: &[&str], allow_not_applicable: bool) -> ReviewCriterionDto {
    ReviewCriterionDto {
        id: id.to_owned(),
        label: label.to_owned(),
        field_ids: field_ids.iter().map(|value| (*value).to_owned()).collect(),
        allow_not_applicable: allow_not_applicable.then_some(true),
    }
}

pub fn catalog() -> Vec<PageTemplateDto> {
    vec![
        PageTemplateDto {
            id: "seminar-akademik".to_owned(),
            title: "Pendaftaran Seminar Akademik".to_owned(),
            short_title: "Seminar".to_owned(),
            description: "Formulir pendaftaran seminar atau konferensi akademik dengan data peserta, berkas pendukung, dan persetujuan panitia.".to_owned(),
            category: "Academic".to_owned(),
            color: "#2563eb".to_owned(),
            icon: "academic".to_owned(),
            badge: Some("Populer".to_owned()),
            highlights: vec![
                "Identitas peserta & institusi".to_owned(),
                "Berkas pendukung dan kebutuhan khusus".to_owned(),
                "Persetujuan panitia, tiket, dan pelacakan SLA".to_owned(),
            ],
            fields: vec![
                typed_field("f_heading_identity", "heading", "Identitas peserta", false),
                text_field("f_name", "Nama lengkap", true),
                typed_field("f_email", "email", "Email aktif", true),
                text_field("f_institution", "Institusi / afiliasi", true),
                options_field(
                    "f_role",
                    "dropdown",
                    "Kategori peserta",
                    true,
                    &[
                        ("mahasiswa", "Mahasiswa"),
                        ("dosen", "Dosen / peneliti"),
                        ("umum", "Umum"),
                    ],
                ),
                options_field(
                    "f_attendance",
                    "choice",
                    "Mode kehadiran",
                    true,
                    &[("offline", "Hadir langsung"), ("online", "Daring")],
                ),
                typed_field("f_file", "file", "Berkas pendukung (opsional)", false),
                typed_field("f_notes", "paragraph", "Kebutuhan khusus / catatan", false),
                typed_field("f_terms", "terms", "Saya menyetujui ketentuan kegiatan", true),
            ],
            settings: PageTemplateSettingsDto {
                collect_responses: true,
                receipt: true,
                approval: true,
                ticket: true,
                show_tracking_stages: true,
                enable_sla_tracking: true,
                sla_hours: 48,
                review_criteria: vec![
                    criterion("identitas", "Identitas peserta", &["f_name", "f_email"], false),
                    criterion("berkas", "Kelengkapan berkas", &["f_file"], true),
                ],
            },
        },
        PageTemplateDto {
            id: "pendaftaran-acara".to_owned(),
            title: "Pendaftaran Acara".to_owned(),
            short_title: "Acara".to_owned(),
            description: "Formulir pendaftaran acara umum dengan pilihan sesi, jumlah peserta, dan tiket check-in.".to_owned(),
            category: "Events".to_owned(),
            color: "#d97706".to_owned(),
            icon: "event".to_owned(),
            badge: None,
            highlights: vec![
                "Pilihan sesi acara".to_owned(),
                "Jumlah peserta dan kontak".to_owned(),
                "Tiket check-in dengan pelacakan tahap".to_owned(),
            ],
            fields: vec![
                text_field("f_name", "Nama pendaftar", true),
                typed_field("f_email", "email", "Email", true),
                typed_field("f_phone", "phone", "Nomor WhatsApp / telepon", true),
                options_field(
                    "f_session",
                    "dropdown",
                    "Sesi yang diikuti",
                    true,
                    &[("sesi-1", "Sesi 1"), ("sesi-2", "Sesi 2"), ("keduanya", "Kedua sesi")],
                ),
                typed_field("f_count", "number", "Jumlah peserta", true),
                typed_field("f_notes", "paragraph", "Catatan tambahan", false),
                typed_field("f_terms", "terms", "Saya menyetujui ketentuan acara", true),
            ],
            settings: PageTemplateSettingsDto {
                collect_responses: true,
                receipt: true,
                approval: false,
                ticket: true,
                show_tracking_stages: true,
                enable_sla_tracking: false,
                sla_hours: 24,
                review_criteria: Vec::new(),
            },
        },
        PageTemplateDto {
            id: "mentoring-karier".to_owned(),
            title: "Pendaftaran Mentoring Karier".to_owned(),
            short_title: "Karier".to_owned(),
            description: "Formulir pendaftaran program mentoring karier dengan bidang minat, layanan, dan motivasi peserta.".to_owned(),
            category: "Career".to_owned(),
            color: "#0f7a4f".to_owned(),
            icon: "career".to_owned(),
            badge: Some("Baru".to_owned()),
            highlights: vec![
                "Bidang minat karier".to_owned(),
                "Pilihan layanan mentoring".to_owned(),
                "Persetujuan dengan kriteria motivasi & kontak".to_owned(),
            ],
            fields: vec![
                text_field("f_name", "Nama lengkap", true),
                typed_field("f_email", "email", "Email aktif", true),
                typed_field("f_phone", "phone", "Nomor telepon", false),
                options_field(
                    "f_interest",
                    "dropdown",
                    "Bidang minat utama",
                    true,
                    &[
                        ("konsultasi", "Konsultasi karier"),
                        ("wawancara", "Persiapan wawancara"),
                        ("portofolio", "Portofolio & CV"),
                        ("jaringan", "Jaringan profesional"),
                    ],
                ),
                options_field(
                    "f_services",
                    "checkboxes",
                    "Layanan yang diminati",
                    false,
                    &[
                        ("review-cv", "Review CV"),
                        ("mock-interview", "Mock interview"),
                        ("sesi-1on1", "Sesi 1-on-1"),
                    ],
                ),
                typed_field("f_motivation", "paragraph", "Motivasi mengikuti mentoring", true),
                typed_field("f_terms", "terms", "Saya menyetujui ketentuan program", true),
            ],
            settings: PageTemplateSettingsDto {
                collect_responses: true,
                receipt: true,
                approval: true,
                ticket: false,
                show_tracking_stages: false,
                enable_sla_tracking: true,
                sla_hours: 72,
                review_criteria: vec![
                    criterion("kontak", "Kontak peserta", &["f_name", "f_email"], false),
                    criterion("motivasi", "Motivasi & kesiapan", &["f_motivation"], false),
                ],
            },
        },
        PageTemplateDto {
            id: "survei-layanan".to_owned(),
            title: "Survei Umpan Balik Layanan".to_owned(),
            short_title: "Survei".to_owned(),
            description: "Survei singkat kualitas layanan dengan rating, tingkat kepuasan, dan saran perbaikan.".to_owned(),
            category: "Quality".to_owned(),
            color: "#7c3aed".to_owned(),
            icon: "survey".to_owned(),
            badge: None,
            highlights: vec![
                "Rating layanan dan kecepatan".to_owned(),
                "Tingkat kepuasan keseluruhan".to_owned(),
                "Saran perbaikan terbuka".to_owned(),
            ],
            fields: vec![
                text_field("f_respondent", "Nama responden (opsional)", false),
                typed_field("f_rating_service", "rating", "Penilaian kualitas layanan", true),
                typed_field("f_rating_speed", "rating", "Penilaian kecepatan layanan", true),
                options_field(
                    "f_satisfaction",
                    "dropdown",
                    "Kepuasan keseluruhan",
                    true,
                    &[
                        ("sangat-puas", "Sangat puas"),
                        ("puas", "Puas"),
                        ("cukup", "Cukup"),
                        ("kurang", "Kurang"),
                    ],
                ),
                typed_field("f_suggestion", "paragraph", "Saran perbaikan", false),
                options_field(
                    "f_followup",
                    "choice",
                    "Bersedia dihubungi untuk tindak lanjut?",
                    false,
                    &[("ya", "Ya"), ("tidak", "Tidak")],
                ),
            ],
            settings: PageTemplateSettingsDto {
                collect_responses: true,
                receipt: false,
                approval: false,
                ticket: false,
                show_tracking_stages: false,
                enable_sla_tracking: false,
                sla_hours: 24,
                review_criteria: Vec::new(),
            },
        },
    ]
}

pub fn find(template_id: &str) -> Option<PageTemplateDto> {
    let trimmed = template_id.trim();
    catalog().into_iter().find(|template| template.id == trimmed)
}

pub async fn catalog_for(auth: &AuthUser) -> Result<PageTemplateCatalogDto, AppError> {
    workspace_settings::require_feature(auth.workspace_id, "pages").await?;
    if !(auth.has_permission(PERM_CREATE)
        || auth.has_permission(PERM_EDIT)
        || auth.has_permission(PERM_PUBLISH)
        || auth.has_permission(PERM_RESPONSES))
    {
        return Err(AppError::Forbidden);
    }
    Ok(PageTemplateCatalogDto { templates: catalog() })
}
