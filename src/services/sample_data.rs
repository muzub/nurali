use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

use laravel::db;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::auth::{AuthUser, PERM_RESPONSES, PERM_SETTINGS, ROLE_ADMIN, ROLE_SUPER_ADMIN};
use crate::dto::documents::{DocumentBlockDto, DocumentTemplateDto, DocumentTemplateInput, FieldRowDto};
use crate::dto::pages::{ChoiceDto, FieldDto, SubmissionAnswerDto};
use crate::dto::sample_data::{
    DeleteSampleDataResultDto, PurgeSampleResponsesResultDto, SampleDataStatusDto, SampleResponsesStatsDto,
};
use crate::services::pages::{self, StoredPageSettings};
use crate::services::shortlinks::{self, StoredLinkSettings};
use crate::services::{audit, documents, library as library_service};
use crate::support::AppError;

pub const ENTITY_PROJECT: &str = "project";
pub const ENTITY_ASSET: &str = "asset";
pub const ENTITY_DATASET: &str = "dataset";
pub const ENTITY_OPTION_LIST: &str = "option_list";
pub const ENTITY_LIBRARY_ASSET: &str = "library_asset";
pub const ENTITY_DOCUMENT_TEMPLATE: &str = "document_template";

pub const SAMPLE_PROJECT_NAME: &str = "Contoh Kampus — Data Sample";
const SAMPLE_PROJECT_DESCRIPTION: &str = "Proyek fiktif berisi data contoh (sample) untuk mencoba fitur Nuralink. Semua nama, formulir, tautan, dan berkas di sini hanyalah ilustrasi dan bukan data nyata.";
const SAMPLE_PROJECT_COLOR: &str = "#0ea5e9";
const SAMPLE_PAGE_COLOR: &str = "#10b981";
const SAMPLE_LINK_COLOR: &str = "#3b82f6";

const LIBRARY_ROOT: &str = "uploads";
const LIBRARY_SUBDIR: &str = "library";

const SAMPLE_DATASET_PRODI_TITLE: &str = "Program Studi (Sample)";
const SAMPLE_DATASET_MAHASISWA_TITLE: &str = "Mahasiswa (Sample)";
const SAMPLE_OPTION_BEASISWA_NAME: &str = "Kategori Beasiswa (Sample)";
const SAMPLE_OPTION_STATUS_NAME: &str = "Status Kepesertaan (Sample)";
const SAMPLE_TEMPLATE_NAME: &str = "Surat Keterangan Aktif (Sample)";

const SAMPLE_PAGE_BEASISWA_TITLE: &str = "Pendaftaran Beasiswa Contoh 2026 (Sample)";
const SAMPLE_PAGE_MAGANG_TITLE: &str = "Pendaftaran Magang Kampus Contoh 2026 (Sample)";
const SAMPLE_PAGE_SURVEI_TITLE: &str = "Survei Kepuasan Akademik (Sample)";
const SAMPLE_PAGE_SEMINAR_TITLE: &str = "Pendaftaran Seminar Karier Contoh 2026 (Sample)";
const SAMPLE_PAGE_ORGANISASI_TITLE: &str = "Pendaftaran Organisasi Mahasiswa Contoh 2026 (Sample)";
const SAMPLE_PAGE_SURAT_TITLE: &str = "Permohonan Surat Keterangan Aktif (Sample)";

const SAMPLE_LINK_BEASISWA_TITLE: &str = "Info Beasiswa Contoh 2026 (Sample)";
const SAMPLE_LINK_MAGANG_TITLE: &str = "Info Magang Contoh 2026 (Sample)";
const SAMPLE_LINK_INFO_TITLE: &str = "Info Kampus Contoh (Sample)";

const PRODI_COLUMNS: &[&str] = &["Kode", "Nama", "Fakultas", "Jenjang"];
const PRODI_ROWS: &[&[&str]] = &[
    &["TI", "Teknik Informatika", "Fakultas Ilmu Komputer", "S1"],
    &["SI", "Sistem Informasi", "Fakultas Ilmu Komputer", "S1"],
    &["AK", "Akuntansi", "Fakultas Ekonomi dan Bisnis", "S1"],
    &["MN", "Manajemen", "Fakultas Ekonomi dan Bisnis", "S1"],
    &["HK", "Ilmu Hukum", "Fakultas Hukum", "S1"],
];
const MAHASISWA_COLUMNS: &[&str] = &["NIM", "Nama", "Program Studi", "Email", "Status"];
const MAHASISWA_ROWS: &[&[&str]] = &[
    &[
        "2026001",
        "Alya Rahmawati",
        "Teknik Informatika",
        "alya.rahmawati@example.test",
        "Aktif",
    ],
    &[
        "2026002",
        "Bima Prakoso",
        "Sistem Informasi",
        "bima.prakoso@example.test",
        "Aktif",
    ],
    &[
        "2026003",
        "Citra Maharani",
        "Akuntansi",
        "citra.maharani@example.test",
        "Aktif",
    ],
    &[
        "2026004",
        "Dimas Anggara",
        "Manajemen",
        "dimas.anggara@example.test",
        "Cuti",
    ],
    &[
        "2026005",
        "Eka Wulandari",
        "Ilmu Hukum",
        "eka.wulandari@example.test",
        "Aktif",
    ],
    &[
        "2026006",
        "Fajar Nugroho",
        "Teknik Informatika",
        "fajar.nugroho@example.test",
        "Aktif",
    ],
    &[
        "2026007",
        "Gita Puspita",
        "Sistem Informasi",
        "gita.puspita@example.test",
        "Lulus",
    ],
    &[
        "2026008",
        "Hendra Saputra",
        "Akuntansi",
        "hendra.saputra@example.test",
        "Aktif",
    ],
    &[
        "2026009",
        "Indah Permata",
        "Manajemen",
        "indah.permata@example.test",
        "Aktif",
    ],
    &[
        "2026010",
        "Joko Susilo",
        "Ilmu Hukum",
        "joko.susilo@example.test",
        "Cuti",
    ],
    &[
        "2026011",
        "Kartika Sari",
        "Teknik Informatika",
        "kartika.sari@example.test",
        "Aktif",
    ],
    &[
        "2026012",
        "Lutfi Hakim",
        "Sistem Informasi",
        "lutfi.hakim@example.test",
        "Aktif",
    ],
];
const OPTION_BEASISWA_OPTIONS: &[&str] = &[
    "Beasiswa Prestasi",
    "Beasiswa Ekonomi",
    "Beasiswa Riset",
    "Beasiswa Atlet",
];
const OPTION_STATUS_OPTIONS: &[&str] = &["Aktif", "Cuti", "Lulus"];

const SAMPLE_DATES: &[&str] = &[
    "2026-01-05",
    "2026-01-12",
    "2026-01-19",
    "2026-02-02",
    "2026-02-09",
    "2026-02-16",
    "2026-03-02",
    "2026-03-09",
    "2026-03-16",
    "2026-03-23",
];

const SAMPLE_USER_AGENTS: &[&str] = &[
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
    "Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Mobile Safari/537.36",
    "Mozilla/5.0 (iPhone; CPU iPhone OS 17_5 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.5 Mobile/15E148 Safari/604.1",
    "Mozilla/5.0 (iPad; CPU OS 17_5 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.5 Mobile/15E148 Safari/604.1",
    "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.5 Safari/605.1.15",
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:132.0) Gecko/20100101 Firefox/132.0",
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 Edg/131.0.0.0",
];

const SAMPLE_REFERRERS: &[&str] = &[
    "",
    "https://www.google.com/search?q=beasiswa+contoh",
    "https://www.instagram.com/contoh.kampus/",
    "https://web.whatsapp.com/",
    "https://www.linkedin.com/feed/",
    "https://x.com/contoh_kampus",
    "https://www.facebook.com/contohkampus",
    "https://www.youtube.com/results?search_query=magang+contoh",
    "https://www.google.com/search?q=info+kampus+contoh",
];

const SAMPLE_TRAFFIC_EVENT_TYPES: &[&[&str]] = &[
    &[
        "view", "view", "view", "view", "view", "view", "view", "click", "click", "redirect", "redirect", "redirect",
    ],
    &[
        "view", "view", "view", "view", "view", "view", "click", "click", "redirect", "redirect",
    ],
    &["view", "view", "view", "view", "view", "click", "redirect", "redirect"],
];

const SAMPLE_REJECTION_REASONS: &[&str] = &[
    "Berkas contoh belum lengkap: pastikan seluruh isian wajib terisi.",
    "Data contoh tidak sesuai dengan ketentuan kategori yang dipilih.",
    "Kuota contoh untuk periode ini sudah terpenuhi.",
    "Mohon maaf, jadwal contoh yang dipilih tidak tersedia.",
    "Dokumen pendukung contoh belum dilampirkan.",
];

const SAMPLE_BEASISWA_CATEGORIES: &[&str] = OPTION_BEASISWA_OPTIONS;
const SAMPLE_BEASISWA_REASONS: &[&str] = &[
    "Ingin mengembangkan kemampuan riset dan menulis ilmiah.",
    "Membantu meringankan biaya kuliah selama satu semester contoh.",
    "Aktif dalam kegiatan kemahasiswaan dan ingin melanjutkan prestasi.",
    "Tertarik mengikuti program pelatihan kepemimpinan contoh.",
    "Ingin berkontribusi pada proyek riset kampus contoh.",
    "Mendukung persiapan studi lanjut setelah lulus.",
];
const SAMPLE_MAGANG_DIVISIONS: &[&str] = &["Konten & Publikasi", "Data & Riset", "Layanan Mahasiswa"];
const SAMPLE_MAGANG_SKILLS: &[&str] = &["Komunikasi", "Desain Grafis", "Analisis Data", "Penulisan"];
const SAMPLE_SEMESTERS: &[&str] = &["Semester 2", "Semester 4", "Semester 6", "Semester 8"];
const SAMPLE_SURVEY_ISSUES: &[&str] = &[
    "Jadwal Kuliah",
    "Informasi Nilai",
    "Layanan Beasiswa",
    "Fasilitas Ruang",
];
const SAMPLE_SURVEY_SUGGESTIONS: &[&str] = &[
    "Perbanyak informasi jadwal perubahan kuliah melalui pengumuman contoh.",
    "Tambahkan ruang diskusi yang nyaman untuk kelompok belajar.",
    "Sederhanakan alur pengajuan beasiswa contoh di portal akademik.",
    "Tingkatkan kecepatan layanan administrasi saat periode ujian.",
    "Buka lebih banyak jam layanan konsultasi akademik.",
];
const SAMPLE_SEMINAR_SESSIONS: &[&str] = &["Sesi Pagi (09.00)", "Sesi Siang (13.00)"];
const SAMPLE_ORGANIZATIONS: &[&str] = &["BEM Contoh", "HMJ Contoh", "UKM Contoh"];
const SAMPLE_ORGANIZATION_ROLES: &[&str] = &["Anggota", "Sekretaris", "Hubungan Masyarakat", "Logistik"];
const SAMPLE_ORGANIZATION_INTERESTS: &[&str] = &["Kepemimpinan", "Kegiatan Sosial", "Olahraga", "Seni"];
const SAMPLE_ORGANIZATION_MOTIVATIONS: &[&str] = &[
    "Ingin melatih kemampuan koordinasi dan kerja sama tim.",
    "Tertarik mengikuti kegiatan sosial untuk lingkungan kampus.",
    "Ingin mengembangkan hobi dan jaringan pertemanan baru.",
    "Bersama teman satu program studi ingin membuat kegiatan contoh.",
];
const SAMPLE_SURAT_PURPOSES: &[&str] = &[
    "Pengajuan beasiswa Ekonomi (contoh)",
    "Persiapan magang kampus contoh",
    "Pendaftaran kegiatan organisasi mahasiswa contoh",
    "Keperluan administrasi akademik ilustratif",
];

#[derive(db::FromRow)]
struct RegistryItemRow {
    entity_type: String,
    entity_id: Uuid,
    created_at: Timestamp,
}

#[derive(db::FromRow)]
struct StoragePathRow {
    storage_path: String,
}

struct RegistrySnapshot {
    project_ids: Vec<Uuid>,
    asset_ids: Vec<Uuid>,
    dataset_ids: Vec<Uuid>,
    option_list_ids: Vec<Uuid>,
    library_asset_ids: Vec<Uuid>,
    template_ids: Vec<Uuid>,
}

impl RegistrySnapshot {
    fn from_items(items: &[RegistryItemRow]) -> Self {
        let mut snapshot = Self {
            project_ids: Vec::new(),
            asset_ids: Vec::new(),
            dataset_ids: Vec::new(),
            option_list_ids: Vec::new(),
            library_asset_ids: Vec::new(),
            template_ids: Vec::new(),
        };
        for item in items {
            match item.entity_type.as_str() {
                ENTITY_PROJECT => snapshot.project_ids.push(item.entity_id),
                ENTITY_ASSET => snapshot.asset_ids.push(item.entity_id),
                ENTITY_DATASET => snapshot.dataset_ids.push(item.entity_id),
                ENTITY_OPTION_LIST => snapshot.option_list_ids.push(item.entity_id),
                ENTITY_LIBRARY_ASSET => snapshot.library_asset_ids.push(item.entity_id),
                ENTITY_DOCUMENT_TEMPLATE => snapshot.template_ids.push(item.entity_id),
                _ => {}
            }
        }
        snapshot
    }
}

struct SampleStudent {
    name: &'static str,
    email_local: &'static str,
    nim: &'static str,
    prodi: &'static str,
}

const SAMPLE_STUDENTS: &[SampleStudent] = &[
    SampleStudent {
        name: "Alya Rahmawati",
        email_local: "alya.rahmawati",
        nim: "2026001",
        prodi: "Teknik Informatika",
    },
    SampleStudent {
        name: "Bima Prakoso",
        email_local: "bima.prakoso",
        nim: "2026002",
        prodi: "Sistem Informasi",
    },
    SampleStudent {
        name: "Citra Maharani",
        email_local: "citra.maharani",
        nim: "2026003",
        prodi: "Akuntansi",
    },
    SampleStudent {
        name: "Dimas Anggara",
        email_local: "dimas.anggara",
        nim: "2026004",
        prodi: "Manajemen",
    },
    SampleStudent {
        name: "Eka Wulandari",
        email_local: "eka.wulandari",
        nim: "2026005",
        prodi: "Ilmu Hukum",
    },
    SampleStudent {
        name: "Fajar Nugroho",
        email_local: "fajar.nugroho",
        nim: "2026006",
        prodi: "Teknik Informatika",
    },
    SampleStudent {
        name: "Gita Puspita",
        email_local: "gita.puspita",
        nim: "2026007",
        prodi: "Sistem Informasi",
    },
    SampleStudent {
        name: "Hendra Saputra",
        email_local: "hendra.saputra",
        nim: "2026008",
        prodi: "Akuntansi",
    },
    SampleStudent {
        name: "Indah Permata",
        email_local: "indah.permata",
        nim: "2026009",
        prodi: "Manajemen",
    },
    SampleStudent {
        name: "Joko Susilo",
        email_local: "joko.susilo",
        nim: "2026010",
        prodi: "Ilmu Hukum",
    },
    SampleStudent {
        name: "Kartika Sari",
        email_local: "kartika.sari",
        nim: "2026011",
        prodi: "Teknik Informatika",
    },
    SampleStudent {
        name: "Lutfi Hakim",
        email_local: "lutfi.hakim",
        nim: "2026012",
        prodi: "Sistem Informasi",
    },
    SampleStudent {
        name: "Maya Anggraini",
        email_local: "maya.anggraini",
        nim: "2026013",
        prodi: "Akuntansi",
    },
    SampleStudent {
        name: "Naufal Rizky",
        email_local: "naufal.rizky",
        nim: "2026014",
        prodi: "Manajemen",
    },
    SampleStudent {
        name: "Olivia Safitri",
        email_local: "olivia.safitri",
        nim: "2026015",
        prodi: "Ilmu Hukum",
    },
    SampleStudent {
        name: "Putra Mahendra",
        email_local: "putra.mahendra",
        nim: "2026016",
        prodi: "Teknik Informatika",
    },
    SampleStudent {
        name: "Qori Amalia",
        email_local: "qori.amalia",
        nim: "2026017",
        prodi: "Sistem Informasi",
    },
    SampleStudent {
        name: "Raka Firmansyah",
        email_local: "raka.firmansyah",
        nim: "2026018",
        prodi: "Akuntansi",
    },
];

#[derive(Clone, Copy)]
struct SampleReviewState {
    status: &'static str,
    review_stage: &'static str,
    review_revision: i64,
}

const REVIEW_RECEIVED: SampleReviewState = SampleReviewState {
    status: "pending",
    review_stage: "received",
    review_revision: 1,
};
const REVIEW_IN_REVIEW: SampleReviewState = SampleReviewState {
    status: "pending",
    review_stage: "in_review",
    review_revision: 2,
};
const REVIEW_APPROVED: SampleReviewState = SampleReviewState {
    status: "approved",
    review_stage: "approved",
    review_revision: 3,
};
const REVIEW_REJECTED: SampleReviewState = SampleReviewState {
    status: "rejected",
    review_stage: "rejected",
    review_revision: 3,
};

const SAMPLE_BEASISWA_STATES: &[SampleReviewState] = &[
    REVIEW_APPROVED,
    REVIEW_APPROVED,
    REVIEW_REJECTED,
    REVIEW_IN_REVIEW,
    REVIEW_RECEIVED,
    REVIEW_APPROVED,
    REVIEW_IN_REVIEW,
    REVIEW_REJECTED,
    REVIEW_APPROVED,
    REVIEW_RECEIVED,
    REVIEW_APPROVED,
    REVIEW_IN_REVIEW,
    REVIEW_RECEIVED,
    REVIEW_REJECTED,
];
const SAMPLE_MAGANG_STATES: &[SampleReviewState] = &[
    REVIEW_APPROVED,
    REVIEW_IN_REVIEW,
    REVIEW_APPROVED,
    REVIEW_REJECTED,
    REVIEW_RECEIVED,
    REVIEW_APPROVED,
    REVIEW_IN_REVIEW,
    REVIEW_REJECTED,
    REVIEW_APPROVED,
    REVIEW_RECEIVED,
];
const SAMPLE_SURVEI_STATES: &[SampleReviewState] = &[
    REVIEW_RECEIVED,
    REVIEW_RECEIVED,
    REVIEW_RECEIVED,
    REVIEW_RECEIVED,
    REVIEW_RECEIVED,
    REVIEW_RECEIVED,
    REVIEW_RECEIVED,
    REVIEW_RECEIVED,
    REVIEW_RECEIVED,
    REVIEW_RECEIVED,
];
const SAMPLE_SEMINAR_STATES: &[SampleReviewState] = &[
    REVIEW_APPROVED,
    REVIEW_RECEIVED,
    REVIEW_APPROVED,
    REVIEW_REJECTED,
    REVIEW_APPROVED,
    REVIEW_RECEIVED,
    REVIEW_APPROVED,
    REVIEW_REJECTED,
];
const SAMPLE_ORGANISASI_STATES: &[SampleReviewState] = &[
    REVIEW_APPROVED,
    REVIEW_IN_REVIEW,
    REVIEW_APPROVED,
    REVIEW_REJECTED,
    REVIEW_RECEIVED,
    REVIEW_APPROVED,
    REVIEW_IN_REVIEW,
    REVIEW_REJECTED,
    REVIEW_APPROVED,
    REVIEW_RECEIVED,
];
const SAMPLE_SURAT_STATES: &[SampleReviewState] = &[
    REVIEW_APPROVED,
    REVIEW_APPROVED,
    REVIEW_RECEIVED,
    REVIEW_REJECTED,
    REVIEW_IN_REVIEW,
    REVIEW_APPROVED,
    REVIEW_APPROVED,
    REVIEW_RECEIVED,
];

struct SampleLibraryFile {
    id: Uuid,
    name: &'static str,
    mime_type: String,
    extension: String,
    data: Vec<u8>,
}

struct InsertedPage {
    asset_id: Uuid,
    fields: Vec<FieldDto>,
    settings: StoredPageSettings,
}

struct InsertedLink {
    asset_id: Uuid,
    target: String,
    utm: BTreeMap<String, String>,
}

enum GenerateOutcome {
    AlreadyExists,
    Generated,
}

struct DeleteOutcome {
    result: DeleteSampleDataResultDto,
    storage_paths: Vec<String>,
}

fn ensure_manage_allowed(auth: &AuthUser) -> Result<(), AppError> {
    let is_admin = matches!(auth.role_id.as_str(), ROLE_SUPER_ADMIN | ROLE_ADMIN);
    if is_admin && auth.has_permission(PERM_SETTINGS) {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

pub async fn status(auth: &AuthUser) -> Result<SampleDataStatusDto, AppError> {
    if !auth.has_permission(PERM_SETTINGS) {
        return Err(AppError::Forbidden);
    }
    build_status(auth.workspace_id).await
}

pub async fn sample_responses_stats(auth: &AuthUser) -> Result<SampleResponsesStatsDto, AppError> {
    if !auth.has_permission(PERM_RESPONSES) {
        return Err(AppError::Forbidden);
    }
    let workspace_id = auth.workspace_id;
    let sample_count = db::query!(
        "SELECT count(*) AS count FROM submissions WHERE workspace_id = {workspace_id} AND is_sample = true"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);
    Ok(SampleResponsesStatsDto {
        sample_count,
        can_purge: sample_count > 0,
    })
}

pub async fn purge_sample_responses(auth: &AuthUser) -> Result<PurgeSampleResponsesResultDto, AppError> {
    if !auth.has_permission(PERM_SETTINGS) {
        return Err(AppError::Forbidden);
    }
    let workspace_id = auth.workspace_id;
    let purged = db::transaction(async |_| {
        let purged = db::query!(
            "SELECT count(*) AS count FROM submissions WHERE workspace_id = {workspace_id} AND is_sample = true"
        )
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
        db::query!("DELETE FROM submissions WHERE workspace_id = {workspace_id} AND is_sample = true")
            .delete()
            .await?;

        let affected_assets = db::query!(
            "SELECT asset_id, count(*)::bigint AS count
             FROM traffic_events
             WHERE workspace_id = {workspace_id}
               AND (source = 'sample' OR ip_hash LIKE 'sample-data-traffic:%')
             GROUP BY asset_id"
        )
        .select()
        .await?;
        for row in affected_assets {
            let asset_id: Uuid = row.try_get("asset_id")?;
            let removed: i64 = row.try_get("count")?;
            db::query!(
                "UPDATE assets SET views = GREATEST(views - {removed}, 0)
                 WHERE id = {asset_id} AND workspace_id = {workspace_id}"
            )
            .update()
            .await?;
        }
        db::query!(
            "DELETE FROM traffic_events
             WHERE workspace_id = {workspace_id}
               AND (source = 'sample' OR ip_hash LIKE 'sample-data-traffic:%')"
        )
        .delete()
        .await?;
        if let Err(error) = audit::record_for(
            auth,
            "sample_responses_purged",
            "workspace",
            &workspace_id.to_string(),
            json!({ "purged": purged }),
        )
        .await
        {
            tracing::warn!(%error, "sample response purge audit record failed");
        }
        Ok(purged)
    })
    .await
    .map_err(AppError::from)?;
    Ok(PurgeSampleResponsesResultDto {
        purged,
        message: format!("{purged} sample responses successfully purged"),
    })
}

async fn load_registry_items(workspace_id: Uuid) -> Result<Vec<RegistryItemRow>, AppError> {
    let rows = db::query!(
        "SELECT entity_type, entity_id, created_at
         FROM sample_data_items
         WHERE workspace_id = {workspace_id}
         ORDER BY created_at ASC, id ASC"
    )
    .select_as::<RegistryItemRow>()
    .await?;
    Ok(rows)
}

async fn build_status(workspace_id: Uuid) -> Result<SampleDataStatusDto, AppError> {
    let items = load_registry_items(workspace_id).await?;
    if items.is_empty() {
        return Ok(SampleDataStatusDto::default());
    }
    let snapshot = RegistrySnapshot::from_items(&items);
    let items_count = i64::try_from(items.len()).unwrap_or(i64::MAX);
    let generated_at = items.iter().map(|item| item.created_at).min();

    let asset_ids = snapshot.asset_ids.clone();
    let published_pages_count = if asset_ids.is_empty() {
        0
    } else {
        db::query!(
            "SELECT count(*) AS count FROM assets
             WHERE workspace_id = {workspace_id} AND type = 'page' AND status = 'Published'
               AND deleted_at IS NULL AND id IN ({...asset_ids})"
        )
        .scalar::<i64>()
        .await?
        .unwrap_or(0)
    };
    let links_count = if asset_ids.is_empty() {
        0
    } else {
        db::query!(
            "SELECT count(*) AS count FROM assets
             WHERE workspace_id = {workspace_id} AND type = 'link' AND deleted_at IS NULL
               AND id IN ({...asset_ids})"
        )
        .scalar::<i64>()
        .await?
        .unwrap_or(0)
    };
    let submissions_count = if asset_ids.is_empty() {
        0
    } else {
        db::query!(
            "SELECT count(*) AS count FROM submissions
             WHERE workspace_id = {workspace_id} AND is_sample = true AND asset_id IN ({...asset_ids})"
        )
        .scalar::<i64>()
        .await?
        .unwrap_or(0)
    };

    let dataset_ids = snapshot.dataset_ids.clone();
    let datasets_count = if dataset_ids.is_empty() {
        0
    } else {
        db::query!(
            "SELECT count(*) AS count FROM datasets
             WHERE workspace_id = {workspace_id} AND archived = false AND id IN ({...dataset_ids})"
        )
        .scalar::<i64>()
        .await?
        .unwrap_or(0)
    };

    let option_list_ids = snapshot.option_list_ids.clone();
    let option_lists_count = if option_list_ids.is_empty() {
        0
    } else {
        db::query!(
            "SELECT count(*) AS count FROM option_lists
             WHERE workspace_id = {workspace_id} AND id IN ({...option_list_ids})"
        )
        .scalar::<i64>()
        .await?
        .unwrap_or(0)
    };

    let library_asset_ids = snapshot.library_asset_ids.clone();
    let library_assets_count = if library_asset_ids.is_empty() {
        0
    } else {
        db::query!(
            "SELECT count(*) AS count FROM library_assets
             WHERE workspace_id = {workspace_id} AND deleted_at IS NULL AND id IN ({...library_asset_ids})"
        )
        .scalar::<i64>()
        .await?
        .unwrap_or(0)
    };

    let template_ids = snapshot.template_ids.clone();
    let document_templates_count = if template_ids.is_empty() {
        0
    } else {
        db::query!(
            "SELECT count(*) AS count FROM document_templates
             WHERE workspace_id = {workspace_id} AND deleted_at IS NULL AND id IN ({...template_ids})"
        )
        .scalar::<i64>()
        .await?
        .unwrap_or(0)
    };

    let project_ids = snapshot.project_ids.clone();
    let project_name = if project_ids.is_empty() {
        None
    } else {
        db::query!(
            "SELECT name FROM projects
             WHERE workspace_id = {workspace_id} AND id IN ({...project_ids})
             ORDER BY created_at ASC, id ASC LIMIT 1"
        )
        .select_one_as::<String>()
        .await?
    };

    Ok(SampleDataStatusDto {
        exists: items_count > 0,
        items_count,
        published_pages_count,
        links_count,
        datasets_count,
        option_lists_count,
        library_assets_count,
        document_templates_count,
        submissions_count,
        project_name,
        generated_at,
    })
}

pub async fn generate(auth: &AuthUser) -> Result<SampleDataStatusDto, AppError> {
    ensure_manage_allowed(auth)?;
    let workspace_id = auth.workspace_id;
    if !load_registry_items(workspace_id).await?.is_empty() {
        return build_status(workspace_id).await;
    }

    let template_settings = documents::default_settings();
    let surat_fields = surat_aktif_fields();
    let template = prepare_sample_template(&template_settings, &surat_fields)?;
    let library_ids = [
        laravel::str::uuid7(),
        laravel::str::uuid7(),
        laravel::str::uuid7(),
        laravel::str::uuid7(),
    ];
    let library_files = build_sample_library_files(&library_ids)?;

    let outcome = db::transaction(async |_| {
        let _lock: Option<Uuid> = db::query!("SELECT id FROM workspaces WHERE id = {workspace_id} FOR UPDATE")
            .select_one_as::<Uuid>()
            .await?;
        if !load_registry_items(workspace_id).await?.is_empty() {
            return Ok(GenerateOutcome::AlreadyExists);
        }
        generate_inside_transaction(auth, &library_files, &template).await?;
        Ok(GenerateOutcome::Generated)
    })
    .await;

    match outcome {
        Ok(GenerateOutcome::AlreadyExists) | Ok(GenerateOutcome::Generated) => build_status(workspace_id).await,
        Err(error) => {
            cleanup_sample_library_files(&library_files);
            Err(AppError::from(error))
        }
    }
}

async fn generate_inside_transaction(
    auth: &AuthUser,
    library_files: &[SampleLibraryFile],
    template: &DocumentTemplateDto,
) -> Result<(), AppError> {
    let workspace_id = auth.workspace_id;
    let owner_id = auth.id;

    // Project
    let project_id = laravel::str::uuid7();
    let project_name = SAMPLE_PROJECT_NAME;
    let project_description = SAMPLE_PROJECT_DESCRIPTION;
    let project_color = SAMPLE_PROJECT_COLOR;
    db::query!(
        "INSERT INTO projects (id, workspace_id, name, description, color, is_archived, created_at, updated_at)
         VALUES ({project_id}, {workspace_id}, {project_name}, {project_description}, {project_color}, false, now(), now())"
    )
    .insert()
    .await?;
    db::query!(
        "INSERT INTO project_memberships (project_id, user_id, workspace_id, assigned_at)
         VALUES ({project_id}, {owner_id}, {workspace_id}, now())"
    )
    .insert()
    .await?;
    register_item(workspace_id, ENTITY_PROJECT, project_id, project_name).await?;

    // Datasets
    insert_sample_dataset(
        workspace_id,
        owner_id,
        project_id,
        SAMPLE_DATASET_PRODI_TITLE,
        "Daftar program studi fiktif untuk contoh data master.",
        "Kode",
        PRODI_COLUMNS,
        PRODI_ROWS,
    )
    .await?;
    insert_sample_dataset(
        workspace_id,
        owner_id,
        project_id,
        SAMPLE_DATASET_MAHASISWA_TITLE,
        "Data 12 mahasiswa fiktif dengan email @example.test untuk contoh data master.",
        "NIM",
        MAHASISWA_COLUMNS,
        MAHASISWA_ROWS,
    )
    .await?;

    // Option lists (marked official so they are published to the workspace)
    insert_sample_option_list(
        workspace_id,
        project_id,
        SAMPLE_OPTION_BEASISWA_NAME,
        OPTION_BEASISWA_OPTIONS,
    )
    .await?;
    insert_sample_option_list(
        workspace_id,
        project_id,
        SAMPLE_OPTION_STATUS_NAME,
        OPTION_STATUS_OPTIONS,
    )
    .await?;

    // Published pages
    let beasiswa = insert_sample_page(
        workspace_id,
        owner_id,
        project_id,
        "sample-beasiswa-2026",
        SAMPLE_PAGE_BEASISWA_TITLE,
        "Formulir fiktif pendaftaran beasiswa contoh. Semua data hanya ilustrasi.",
        SAMPLE_PAGE_COLOR,
        beasiswa_fields(),
        sample_page_settings(true, true, None, "personal", true),
    )
    .await?;
    let magang = insert_sample_page(
        workspace_id,
        owner_id,
        project_id,
        "sample-magang-2026",
        SAMPLE_PAGE_MAGANG_TITLE,
        "Formulir fiktif pendaftaran program magang kampus contoh.",
        SAMPLE_PAGE_COLOR,
        magang_fields(),
        sample_page_settings(true, false, None, "personal", true),
    )
    .await?;
    let survei = insert_sample_page(
        workspace_id,
        owner_id,
        project_id,
        "sample-survei-akademik",
        SAMPLE_PAGE_SURVEI_TITLE,
        "Survei fiktif untuk mengukur kepuasan layanan akademik. Semua jawaban bersifat ilustratif.",
        "#8b5cf6",
        survei_fields(),
        sample_page_settings(false, false, None, "aggregate", false),
    )
    .await?;
    let seminar = insert_sample_page(
        workspace_id,
        owner_id,
        project_id,
        "sample-seminar-2026",
        SAMPLE_PAGE_SEMINAR_TITLE,
        "Pendaftaran fiktif untuk seminar karier kampus contoh.",
        "#f59e0b",
        seminar_fields(),
        sample_page_settings(false, true, Some("f_email"), "personal", false),
    )
    .await?;
    let organisasi = insert_sample_page(
        workspace_id,
        owner_id,
        project_id,
        "sample-organisasi-2026",
        SAMPLE_PAGE_ORGANISASI_TITLE,
        "Formulir fiktif pendaftaran anggota organisasi kemahasiswaan contoh.",
        "#ef4444",
        organisasi_fields(),
        sample_page_settings(true, false, None, "personal", true),
    )
    .await?;
    let surat = insert_sample_page(
        workspace_id,
        owner_id,
        project_id,
        "sample-surat-aktif",
        SAMPLE_PAGE_SURAT_TITLE,
        "Formulir fiktif untuk meminta surat keterangan aktif kuliah. Halaman ini juga memuat contoh template dokumen.",
        SAMPLE_PAGE_COLOR,
        surat_aktif_fields(),
        sample_page_settings(true, true, None, "personal", true),
    )
    .await?;

    // Document template attached to the surat page
    insert_sample_template(workspace_id, owner_id, surat.asset_id, template).await?;

    // Published short links
    let link_beasiswa = insert_sample_link(
        workspace_id,
        owner_id,
        project_id,
        "sample-beasiswa",
        SAMPLE_LINK_BEASISWA_TITLE,
        "Tautan pendek contoh menuju halaman informasi beasiswa fiktif.",
        sample_beasiswa_link_settings(),
        3,
        7,
    )
    .await?;
    let link_magang = insert_sample_link(
        workspace_id,
        owner_id,
        project_id,
        "sample-magang",
        SAMPLE_LINK_MAGANG_TITLE,
        "Tautan pendek contoh menuju halaman informasi magang fiktif.",
        sample_magang_link_settings(),
        2,
        6,
    )
    .await?;
    let link_info = insert_sample_link(
        workspace_id,
        owner_id,
        project_id,
        "sample-info-kampus",
        SAMPLE_LINK_INFO_TITLE,
        "Tautan pendek contoh menuju halaman informasi kampus fiktif.",
        sample_info_link_settings(),
        2,
        5,
    )
    .await?;

    insert_sample_traffic_events(workspace_id, project_id, &[&link_beasiswa, &link_magang, &link_info]).await?;

    // Library files
    for file in library_files {
        insert_sample_library_file(workspace_id, owner_id, project_id, file).await?;
    }

    // Submissions
    insert_sample_submissions(
        workspace_id,
        project_id,
        &beasiswa,
        &magang,
        &survei,
        &seminar,
        &organisasi,
        &surat,
    )
    .await?;

    record_sample_audit(
        auth,
        "sample_data_generated",
        json!({
            "project_id": project_id,
            "project_name": project_name,
            "items": 19,
            "pages": 6,
            "links": 3,
            "datasets": 2,
            "option_lists": 2,
            "library_assets": 4,
            "document_templates": 1,
            "submissions": 60,
            "traffic_events": 30,
        }),
    )
    .await;

    Ok(())
}

pub async fn delete(auth: &AuthUser) -> Result<DeleteSampleDataResultDto, AppError> {
    ensure_manage_allowed(auth)?;
    let workspace_id = auth.workspace_id;

    let outcome = db::transaction(async |_| {
        let _lock: Option<Uuid> = db::query!("SELECT id FROM workspaces WHERE id = {workspace_id} FOR UPDATE")
            .select_one_as::<Uuid>()
            .await?;
        let items = load_registry_items(workspace_id).await?;
        if items.is_empty() {
            return Ok(DeleteOutcome {
                result: DeleteSampleDataResultDto::default(),
                storage_paths: Vec::new(),
            });
        }
        let snapshot = RegistrySnapshot::from_items(&items);

        // Library assets: collect storage paths, remove rows in this transaction, delete files after commit.
        let mut storage_paths = Vec::new();
        let mut deleted_library_assets = 0_i64;
        if !snapshot.library_asset_ids.is_empty() {
            let library_ids = snapshot.library_asset_ids.clone();
            let rows: Vec<StoragePathRow> = db::query!(
                "SELECT storage_path FROM library_assets
                 WHERE workspace_id = {workspace_id} AND id IN ({...library_ids})"
            )
            .select_as::<StoragePathRow>()
            .await?;
            storage_paths = rows.into_iter().map(|row| row.storage_path).collect();
            let deleted: u64 = db::query!(
                "DELETE FROM library_assets WHERE workspace_id = {workspace_id} AND id IN ({...library_ids})"
            )
            .delete()
            .await?;
            deleted_library_assets = i64::try_from(deleted).unwrap_or(i64::MAX);
        }

        // Registered document templates are removed before their host assets so the FK cascade on
        // assets.asset_id cannot swallow them before they are counted.
        let mut deleted_document_templates = 0_i64;
        if !snapshot.template_ids.is_empty() {
            let template_ids = snapshot.template_ids.clone();
            let deleted: u64 = db::query!(
                "DELETE FROM document_templates WHERE workspace_id = {workspace_id} AND id IN ({...template_ids})"
            )
            .delete()
            .await?;
            deleted_document_templates = i64::try_from(deleted).unwrap_or(i64::MAX);
        }

        // Registered assets and every dependent row (drafts, versions, submissions, traffic, exports, etc.).
        let existing_asset_ids: Vec<Uuid> = if snapshot.asset_ids.is_empty() {
            Vec::new()
        } else {
            let asset_ids = snapshot.asset_ids.clone();
            db::query!(
                "SELECT id FROM assets WHERE workspace_id = {workspace_id} AND id IN ({...asset_ids})"
            )
            .select_as::<Uuid>()
            .await?
        };
        let mut deleted_submissions = 0_i64;
        let mut deleted_assets = 0_i64;
        if !existing_asset_ids.is_empty() {
            let submissions_count: Option<i64> = db::query!(
                "SELECT count(*) AS count FROM submissions
                 WHERE workspace_id = {workspace_id} AND asset_id IN ({...existing_asset_ids})"
            )
            .scalar::<i64>()
            .await?;
            deleted_submissions = submissions_count.unwrap_or(0);
            db::query!(
                "DELETE FROM submissions WHERE workspace_id = {workspace_id} AND asset_id IN ({...existing_asset_ids})"
            )
            .delete()
            .await?;
            let deleted: u64 = db::query!(
                "DELETE FROM assets WHERE workspace_id = {workspace_id} AND id IN ({...existing_asset_ids})"
            )
            .delete()
            .await?;
            deleted_assets = i64::try_from(deleted).unwrap_or(i64::MAX);
        }

        // Registered datasets (versions and rows cascade).
        let mut deleted_datasets = 0_i64;
        if !snapshot.dataset_ids.is_empty() {
            let dataset_ids = snapshot.dataset_ids.clone();
            let deleted: u64 = db::query!(
                "DELETE FROM datasets WHERE workspace_id = {workspace_id} AND id IN ({...dataset_ids})"
            )
            .delete()
            .await?;
            deleted_datasets = i64::try_from(deleted).unwrap_or(i64::MAX);
        }

        // Registered option lists.
        let mut deleted_option_lists = 0_i64;
        if !snapshot.option_list_ids.is_empty() {
            let option_list_ids = snapshot.option_list_ids.clone();
            let deleted: u64 = db::query!(
                "DELETE FROM option_lists WHERE workspace_id = {workspace_id} AND id IN ({...option_list_ids})"
            )
            .delete()
            .await?;
            deleted_option_lists = i64::try_from(deleted).unwrap_or(i64::MAX);
        }

        // Registered project is removed only when nothing else in the workspace still references it.
        let mut deleted_project = false;
        for project_id in snapshot.project_ids.clone() {
            let exists: Option<Uuid> = db::query!(
                "SELECT id FROM projects WHERE workspace_id = {workspace_id} AND id = {project_id}"
            )
            .select_one_as::<Uuid>()
            .await?;
            if exists.is_none() {
                continue;
            }
            let remaining_references: Option<i64> = db::query!(
                "SELECT
                    (SELECT count(*) FROM assets WHERE workspace_id = {workspace_id} AND project_id = {project_id}) +
                    (SELECT count(*) FROM datasets WHERE workspace_id = {workspace_id} AND project_id = {project_id}) +
                    (SELECT count(*) FROM option_lists WHERE workspace_id = {workspace_id} AND project_id = {project_id}) +
                    (SELECT count(*) FROM library_assets WHERE workspace_id = {workspace_id} AND project_id = {project_id}) +
                    (SELECT count(*) FROM submissions WHERE workspace_id = {workspace_id} AND project_id = {project_id}) +
                    (SELECT count(*) FROM export_jobs WHERE workspace_id = {workspace_id} AND project_id = {project_id}) +
                    (SELECT count(*) FROM traffic_events WHERE workspace_id = {workspace_id} AND project_id = {project_id})
                    AS count"
            )
            .scalar::<i64>()
            .await?;
            if remaining_references.unwrap_or(0) == 0 {
                let deleted: u64 = db::query!(
                    "DELETE FROM projects WHERE workspace_id = {workspace_id} AND id = {project_id}"
                )
                .delete()
                .await?;
                if deleted > 0 {
                    deleted_project = true;
                }
            }
        }

        // Registry rows for this workspace only.
        let deleted_items_raw: u64 =
            db::query!("DELETE FROM sample_data_items WHERE workspace_id = {workspace_id}")
                .delete()
                .await?;
        let deleted_items = i64::try_from(deleted_items_raw).unwrap_or(i64::MAX);

        let result = DeleteSampleDataResultDto {
            deleted_items,
            deleted_assets,
            deleted_submissions,
            deleted_datasets,
            deleted_option_lists,
            deleted_library_assets,
            deleted_document_templates,
            deleted_project,
        };

        if deleted_items > 0 {
            record_sample_audit(
                auth,
                "sample_data_deleted",
                json!({
                    "deleted_items": result.deleted_items,
                    "deleted_assets": result.deleted_assets,
                    "deleted_submissions": result.deleted_submissions,
                    "deleted_datasets": result.deleted_datasets,
                    "deleted_option_lists": result.deleted_option_lists,
                    "deleted_library_assets": result.deleted_library_assets,
                    "deleted_document_templates": result.deleted_document_templates,
                    "deleted_project": result.deleted_project,
                }),
            )
            .await;
        }

        Ok(DeleteOutcome { result, storage_paths })
    })
    .await?;

    for storage_path in &outcome.storage_paths {
        if let Some(path) = storage_file_path(storage_path) {
            let _ = std::fs::remove_file(path);
        }
    }

    Ok(outcome.result)
}

/// Audit writes are best-effort: a nested transaction acts as a savepoint so a failed audit
/// insert can never abort or roll back the surrounding sample data transaction.
async fn record_sample_audit(auth: &AuthUser, action: &str, metadata: Value) {
    let workspace_id = auth.workspace_id;
    let _ = db::transaction(async |_| {
        audit::record_for(auth, action, "sample_data", &workspace_id.to_string(), metadata.clone()).await?;
        Ok(())
    })
    .await;
}

async fn register_item(workspace_id: Uuid, entity_type: &str, entity_id: Uuid, label: &str) -> Result<(), AppError> {
    let id = laravel::str::uuid7();
    let truncated_label: String = label.chars().take(255).collect();
    db::query!(
        "INSERT INTO sample_data_items (id, workspace_id, entity_type, entity_id, label)
         VALUES ({id}, {workspace_id}, {entity_type}, {entity_id}, {truncated_label})"
    )
    .insert()
    .await?;
    Ok(())
}

async fn unique_published_slug(workspace_id: Uuid, base: &str) -> Result<String, AppError> {
    let suffix: String = workspace_id.to_string().replace('-', "").chars().take(6).collect();
    for attempt in 0..32 {
        let candidate = match attempt {
            0 => base.to_owned(),
            1 => format!("{base}-{suffix}"),
            _ => format!("{base}-{suffix}-{attempt}"),
        };
        if !pages::slug_is_valid(&candidate) {
            continue;
        }
        let taken: Option<Uuid> = db::query!(
            "SELECT asset_id FROM asset_published_versions
             WHERE slug = {candidate} AND status = 'active'
             LIMIT 1"
        )
        .select_one_as::<Uuid>()
        .await?;
        if taken.is_none() {
            return Ok(candidate);
        }
    }
    Err(AppError::Internal("unable to allocate a unique sample slug".to_owned()))
}

#[allow(clippy::too_many_arguments)]
async fn insert_sample_dataset(
    workspace_id: Uuid,
    created_by: Uuid,
    project_id: Uuid,
    title: &str,
    description: &str,
    key_column: &str,
    columns: &[&str],
    rows: &[&[&str]],
) -> Result<Uuid, AppError> {
    let dataset_id = laravel::str::uuid7();
    let version_id = laravel::str::uuid7();
    let columns_owned: Vec<String> = columns.iter().map(|column| (*column).to_owned()).collect();
    let columns_json = serde_json::to_value(&columns_owned).map_err(|error| AppError::Internal(error.to_string()))?;
    let columns_version_json = columns_json.clone();

    let mut row_data = Vec::with_capacity(rows.len());
    for row in rows {
        let mut data = serde_json::Map::new();
        let mut key_value = String::new();
        for (index, column) in columns.iter().enumerate() {
            let value = row.get(index).copied().unwrap_or("");
            if *column == key_column {
                key_value = value.to_owned();
            }
            data.insert((*column).to_owned(), Value::String(value.to_owned()));
        }
        row_data.push((key_value, Value::Object(data)));
    }
    let row_count = i32::try_from(row_data.len()).unwrap_or(i32::MAX);

    db::query!(
        "INSERT INTO datasets
         (id, workspace_id, project_id, title, description, key_column, columns, version, archived, row_count,
          created_by, created_at, updated_at)
         VALUES ({dataset_id}, {workspace_id}, {project_id}, {title}, {description}, {key_column}, {columns_json}, 1,
                 false, {row_count}, {created_by}, now(), now())"
    )
    .insert()
    .await?;
    db::query!(
        "INSERT INTO dataset_versions
         (id, dataset_id, version, key_column, columns, row_count, created_by, created_at)
         VALUES ({version_id}, {dataset_id}, 1, {key_column}, {columns_version_json}, {row_count}, {created_by}, now())"
    )
    .insert()
    .await?;
    for (key_value, data) in row_data {
        db::query!(
            "INSERT INTO dataset_rows (version_id, key_value, data)
             VALUES ({version_id}, {key_value}, {data})"
        )
        .insert()
        .await?;
    }

    register_item(workspace_id, ENTITY_DATASET, dataset_id, title).await?;
    Ok(dataset_id)
}

async fn insert_sample_option_list(
    workspace_id: Uuid,
    project_id: Uuid,
    name: &str,
    options: &[&str],
) -> Result<Uuid, AppError> {
    let id = laravel::str::uuid7();
    let options_owned: Vec<String> = options.iter().map(|option| (*option).to_owned()).collect();
    let options_json = serde_json::to_value(&options_owned).map_err(|error| AppError::Internal(error.to_string()))?;
    let publication = json!({
        "official": true,
        "aliases": [],
        "projects": [],
        "parents": {},
    });
    db::query!(
        "INSERT INTO option_lists (id, workspace_id, project_id, name, options, publication, created_at, updated_at)
         VALUES ({id}, {workspace_id}, {project_id}, {name}, {options_json}, {publication}, now(), now())"
    )
    .insert()
    .await?;
    register_item(workspace_id, ENTITY_OPTION_LIST, id, name).await?;
    Ok(id)
}

#[allow(clippy::too_many_arguments)]
async fn insert_sample_page(
    workspace_id: Uuid,
    owner_id: Uuid,
    project_id: Uuid,
    base_slug: &str,
    title: &str,
    description: &str,
    color: &str,
    fields: Vec<FieldDto>,
    settings: StoredPageSettings,
) -> Result<InsertedPage, AppError> {
    let slug = unique_published_slug(workspace_id, base_slug).await?;
    let asset_id = laravel::str::uuid7();
    let version_id = laravel::str::uuid7();
    let fields_json = serde_json::to_value(&fields).map_err(|error| AppError::Internal(error.to_string()))?;
    let settings_json = serde_json::to_value(&settings).map_err(|error| AppError::Internal(error.to_string()))?;

    db::query!(
        "INSERT INTO assets
         (id, workspace_id, project_id, owner_id, type, title, description, slug, status, color, revision, clicks,
          views, created_at, updated_at)
         VALUES ({asset_id}, {workspace_id}, {project_id}, {owner_id}, 'page', {title}, {description}, {slug},
                 'Published', {color}, 1, 0, 0, now(), now())"
    )
    .insert()
    .await?;
    db::query!(
        "INSERT INTO asset_drafts (asset_id, fields, settings, revision, updated_by, updated_at)
         VALUES ({asset_id}, {fields_json}, {settings_json}, 1, {owner_id}, now())"
    )
    .insert()
    .await?;
    db::query!(
        "INSERT INTO asset_published_versions
         (id, asset_id, version, title, description, slug, fields_snapshot, settings_snapshot, published_by,
          published_at, status)
         VALUES ({version_id}, {asset_id}, 1, {title}, {description}, {slug}, {fields_json}, {settings_json},
                 {owner_id}, now(), 'active')"
    )
    .insert()
    .await?;

    register_item(workspace_id, ENTITY_ASSET, asset_id, title).await?;
    Ok(InsertedPage {
        asset_id,
        fields,
        settings,
    })
}

#[allow(clippy::too_many_arguments)]
async fn insert_sample_link(
    workspace_id: Uuid,
    owner_id: Uuid,
    project_id: Uuid,
    base_slug: &str,
    title: &str,
    description: &str,
    settings: StoredLinkSettings,
    clicks: i64,
    views: i64,
) -> Result<InsertedLink, AppError> {
    let slug = unique_published_slug(workspace_id, base_slug).await?;
    let asset_id = laravel::str::uuid7();
    let version_id = laravel::str::uuid7();
    let target = settings.target.clone();
    let utm = settings.utm.clone();
    let link_json = serde_json::to_value(&settings).map_err(|error| AppError::Internal(error.to_string()))?;
    let color = SAMPLE_LINK_COLOR;

    db::query!(
        "INSERT INTO assets
         (id, workspace_id, project_id, owner_id, type, title, description, slug, status, color, revision, clicks,
          views, created_at, updated_at)
         VALUES ({asset_id}, {workspace_id}, {project_id}, {owner_id}, 'link', {title}, {description}, {slug},
                 'Published', {color}, 1, {clicks}, {views}, now(), now())"
    )
    .insert()
    .await?;
    db::query!(
        "INSERT INTO asset_drafts (asset_id, link, revision, updated_by, updated_at)
         VALUES ({asset_id}, {link_json}, 1, {owner_id}, now())"
    )
    .insert()
    .await?;
    db::query!(
        "INSERT INTO asset_published_versions
         (id, asset_id, version, title, description, slug, link_snapshot, published_by, published_at, status)
         VALUES ({version_id}, {asset_id}, 1, {title}, {description}, {slug}, {link_json}, {owner_id}, now(), 'active')"
    )
    .insert()
    .await?;

    register_item(workspace_id, ENTITY_ASSET, asset_id, title).await?;
    Ok(InsertedLink { asset_id, target, utm })
}

fn prepare_sample_template(
    settings: &crate::dto::documents::DocumentSettingsDto,
    fields: &[FieldDto],
) -> Result<DocumentTemplateDto, AppError> {
    documents::normalize_and_validate_template(sample_template_input(), settings, Uuid::nil(), fields)
}

fn sample_template_input() -> DocumentTemplateInput {
    DocumentTemplateInput {
        asset_id: None,
        name: Some(SAMPLE_TEMPLATE_NAME.to_owned()),
        is_default: Some(true),
        is_active: Some(true),
        priority: None,
        match_rule: None,
        purpose: None,
        page_size: None,
        font_family: None,
        font_size_pt: None,
        margins_mm: None,
        default_number_pattern: None,
        letterhead: None,
        letterhead_source: Some("workspace".to_owned()),
        date_locale: None,
        required_fields: Some(vec![
            "f_nama".to_owned(),
            "f_nim".to_owned(),
            "f_prodi".to_owned(),
        ]),
        blocks: Some(vec![
            DocumentBlockDto {
                id: "blk_title".to_owned(),
                block_type: "title_number".to_owned(),
                title: Some("Surat Keterangan Aktif".to_owned()),
                number_template: Some("{seq}/SKA-SAMPLE/{year}".to_owned()),
                attachment_label: Some(String::new()),
                ..DocumentBlockDto::default()
            },
            DocumentBlockDto {
                id: "blk_meta".to_owned(),
                block_type: "letter_meta".to_owned(),
                subject: Some("Surat Keterangan Aktif Kuliah (Sample)".to_owned()),
                recipient_block: Some("Kepada Yth.\nBagian Akademik Contoh Kampus".to_owned()),
                show_date_right: Some(true),
                ..DocumentBlockDto::default()
            },
            DocumentBlockDto {
                id: "blk_opening".to_owned(),
                block_type: "paragraph".to_owned(),
                body: Some(
                    "Yang bertanda tangan di bawah ini menerangkan bahwa mahasiswa berikut adalah mahasiswa aktif pada Contoh Kampus. Seluruh data pada surat ini merupakan data contoh (sample)."
                        .to_owned(),
                ),
                align: Some("justify".to_owned()),
                ..DocumentBlockDto::default()
            },
            DocumentBlockDto {
                id: "blk_fields".to_owned(),
                block_type: "field_table".to_owned(),
                intro: Some("Data Mahasiswa".to_owned()),
                rows: Some(vec![
                    FieldRowDto {
                        id: "r_nama".to_owned(),
                        label: "Nama".to_owned(),
                        value_template: "{{field:f_nama}}".to_owned(),
                        condition: None,
                    },
                    FieldRowDto {
                        id: "r_nim".to_owned(),
                        label: "NIM".to_owned(),
                        value_template: "{{field:f_nim}}".to_owned(),
                        condition: None,
                    },
                    FieldRowDto {
                        id: "r_prodi".to_owned(),
                        label: "Program Studi".to_owned(),
                        value_template: "{{field:f_prodi}}".to_owned(),
                        condition: None,
                    },
                    FieldRowDto {
                        id: "r_semester".to_owned(),
                        label: "Semester".to_owned(),
                        value_template: "{{field:f_semester}}".to_owned(),
                        condition: None,
                    },
                ]),
                ..DocumentBlockDto::default()
            },
            DocumentBlockDto {
                id: "blk_purpose".to_owned(),
                block_type: "paragraph".to_owned(),
                body: Some("Surat keterangan ini dibuat untuk keperluan {{field:f_keperluan}}.".to_owned()),
                align: Some("justify".to_owned()),
                ..DocumentBlockDto::default()
            },
            DocumentBlockDto {
                id: "blk_sign".to_owned(),
                block_type: "signature".to_owned(),
                layout: Some("right".to_owned()),
                city_template: Some("{{issue_city}}".to_owned()),
                role_title: Some("Kepala Bagian Akademik".to_owned()),
                signer_name: Some("Penandatangan Contoh".to_owned()),
                signer_nip: Some("NIP. 0000000000000000".to_owned()),
                omit_signature_date: Some(false),
                ..DocumentBlockDto::default()
            },
            DocumentBlockDto {
                id: "blk_tembusan".to_owned(),
                block_type: "tembusan".to_owned(),
                items: Some(vec!["Arsip Akademik Contoh".to_owned()]),
                ..DocumentBlockDto::default()
            },
        ]),
    }
}

async fn insert_sample_template(
    workspace_id: Uuid,
    owner_id: Uuid,
    asset_id: Uuid,
    template: &DocumentTemplateDto,
) -> Result<Uuid, AppError> {
    let template_id = template.id;
    let name = template.name.as_str();
    let purpose = template.purpose.as_str();
    let is_default = template.is_default;
    let is_active = template.is_active;
    let priority = template.priority;
    let match_rule_json = match &template.match_rule {
        Some(rule) => serde_json::to_string(rule).map_err(|error| AppError::Internal(error.to_string()))?,
        None => String::new(),
    };
    let page_size = template.page_size.as_str();
    let font_family = template.font_family.as_str();
    let font_size_pt = template.font_size_pt;
    let margins_json =
        serde_json::to_value(&template.margins_mm).map_err(|error| AppError::Internal(error.to_string()))?;
    let default_number_pattern = template.default_number_pattern.as_str();
    let letterhead_json =
        serde_json::to_value(&template.letterhead).map_err(|error| AppError::Internal(error.to_string()))?;
    let letterhead_source = template.letterhead_source.as_str();
    let date_locale = template.date_locale.as_str();
    let required_fields_json =
        serde_json::to_value(&template.required_fields).map_err(|error| AppError::Internal(error.to_string()))?;
    let blocks_json = serde_json::to_value(&template.blocks).map_err(|error| AppError::Internal(error.to_string()))?;
    let updated_by = owner_id;

    db::query!(
        "INSERT INTO document_templates
         (id, workspace_id, asset_id, owner_id, name, purpose, is_default, is_active, priority, match_rule, page_size,
          font_family, font_size_pt, margins_mm, default_number_pattern, letterhead, letterhead_source, date_locale,
          required_fields, blocks, revision, created_at, updated_at, updated_by)
         VALUES ({template_id}, {workspace_id}, {asset_id}, {owner_id}, {name}, {purpose}, {is_default}, {is_active},
                 {priority}, NULLIF({match_rule_json}, '')::jsonb, {page_size}, {font_family}, {font_size_pt},
                 {margins_json}, {default_number_pattern}, {letterhead_json}, {letterhead_source}, {date_locale},
                 {required_fields_json}, {blocks_json}, 1, clock_timestamp(), clock_timestamp(), {updated_by})"
    )
    .insert()
    .await?;

    register_item(workspace_id, ENTITY_DOCUMENT_TEMPLATE, template_id, name).await?;
    Ok(template_id)
}

fn sample_ip_hash(workspace_id: Uuid, visitor_seed: usize) -> String {
    let digest = hex::encode(Sha256::digest(
        format!("sample-data-traffic:{workspace_id}:{visitor_seed}").as_bytes(),
    ));
    digest.chars().take(16).collect()
}

async fn insert_sample_traffic_events(
    workspace_id: Uuid,
    project_id: Uuid,
    links: &[&InsertedLink; 3],
) -> Result<(), AppError> {
    for (link_index, link) in links.iter().enumerate() {
        let pattern = SAMPLE_TRAFFIC_EVENT_TYPES[link_index];
        for (event_index, event_type) in pattern.iter().enumerate() {
            let event_type = *event_type;
            let event_id = laravel::str::uuid7();
            let asset_id = link.asset_id;
            let referrer = SAMPLE_REFERRERS[(event_index + link_index * 2) % SAMPLE_REFERRERS.len()];
            let channel = shortlinks::categorize_referrer(referrer);
            let user_agent = SAMPLE_USER_AGENTS[(event_index + link_index + 1) % SAMPLE_USER_AGENTS.len()];
            let (device, browser, os) = shortlinks::parse_user_agent(user_agent);
            let visitor_seed = (link_index * 3 + event_index) % 9;
            let ip_hash = sample_ip_hash(workspace_id, visitor_seed);
            let target_url = if event_type == "view" {
                link.target.clone()
            } else {
                shortlinks::merge_utm(&link.target, &link.utm)
            };
            let age_minutes = 25 + (((link_index * 173 + event_index * 811 + 97) % 9_900) as i32);
            let source = "sample";
            db::query!(
                "INSERT INTO traffic_events
                 (id, workspace_id, project_id, asset_id, event_type, target_url, block_id, channel, device, browser,
                  os, referrer, ip_hash, source, created_at)
                 VALUES ({event_id}, {workspace_id}, {project_id}, {asset_id}, {event_type}, {target_url}, '', {channel},
                         {device}, {browser}, {os}, {referrer}, {ip_hash}, {source},
                         now() - make_interval(mins => {age_minutes}))"
            )
            .insert()
            .await?;
        }
    }
    Ok(())
}

async fn insert_sample_library_file(
    workspace_id: Uuid,
    uploaded_by_user: Uuid,
    project_id: Uuid,
    file: &SampleLibraryFile,
) -> Result<(), AppError> {
    write_library_storage(file.id, &file.extension, &file.data)?;
    let id = file.id;
    let uploaded_by = Some(uploaded_by_user);
    let name = file.name;
    let original_name = file.name;
    let mime_type = file.mime_type.as_str();
    let size_bytes = i64::try_from(file.data.len()).unwrap_or(i64::MAX);
    let sha256 = hex::encode(Sha256::digest(&file.data));
    let storage_path = format!("{LIBRARY_SUBDIR}/{id}.{}", file.extension);
    db::query!(
        "INSERT INTO library_assets
         (id, workspace_id, project_id, uploaded_by, name, original_name, mime_type, size_bytes, sha256, storage_path,
          created_at, updated_at)
         VALUES ({id}, {workspace_id}, {project_id}, {uploaded_by}, {name}, {original_name}, {mime_type}, {size_bytes},
                 {sha256}, {storage_path}, now(), now())"
    )
    .insert()
    .await?;
    register_item(workspace_id, ENTITY_LIBRARY_ASSET, id, name).await?;
    Ok(())
}

fn write_library_storage(asset_id: Uuid, extension: &str, data: &[u8]) -> Result<(), AppError> {
    let directory = Path::new(LIBRARY_ROOT).join(LIBRARY_SUBDIR);
    std::fs::create_dir_all(&directory).map_err(|_| AppError::InternalError)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o700));
    }

    let file_name = format!("{asset_id}.{extension}");
    let full_path = directory.join(&file_name);
    let temp_path = directory.join(format!(".{file_name}.tmp"));

    if std::fs::write(&temp_path, data).is_err() {
        let _ = std::fs::remove_file(&temp_path);
        return Err(AppError::InternalError);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&temp_path, std::fs::Permissions::from_mode(0o600));
    }
    if std::fs::rename(&temp_path, &full_path).is_err() {
        let _ = std::fs::remove_file(&temp_path);
        return Err(AppError::InternalError);
    }
    Ok(())
}

fn storage_file_path(storage_path: &str) -> Option<PathBuf> {
    let relative = Path::new(storage_path);
    if storage_path.trim().is_empty() || relative.is_absolute() {
        return None;
    }
    let mut components = relative.components();
    match components.next() {
        Some(Component::Normal(first)) if first == LIBRARY_SUBDIR => {}
        _ => return None,
    }
    let mut has_file = false;
    for component in components {
        if !matches!(component, Component::Normal(_)) {
            return None;
        }
        has_file = true;
    }
    if !has_file {
        return None;
    }
    Some(Path::new(LIBRARY_ROOT).join(relative))
}

fn cleanup_sample_library_files(files: &[SampleLibraryFile]) {
    for file in files {
        let storage_path = format!("{LIBRARY_SUBDIR}/{}.{}", file.id, file.extension);
        if let Some(path) = storage_file_path(&storage_path) {
            let _ = std::fs::remove_file(path);
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn insert_sample_submissions(
    workspace_id: Uuid,
    project_id: Uuid,
    beasiswa: &InsertedPage,
    magang: &InsertedPage,
    survei: &InsertedPage,
    seminar: &InsertedPage,
    organisasi: &InsertedPage,
    surat: &InsertedPage,
) -> Result<(), AppError> {
    insert_page_submissions(
        workspace_id,
        project_id,
        beasiswa,
        0,
        SAMPLE_BEASISWA_STATES,
        |index, student| {
            json!({
                "f_nama": student.name,
                "f_email": format!("{}@example.test", student.email_local),
                "f_nim": student.nim,
                "f_prodi": student.prodi,
                "f_kategori": SAMPLE_BEASISWA_CATEGORIES[index % SAMPLE_BEASISWA_CATEGORIES.len()],
                "f_ipk": format!("{:.2}", 3.25 + ((index * 7) % 66) as f64 / 100.0),
                "f_alasan": SAMPLE_BEASISWA_REASONS[index % SAMPLE_BEASISWA_REASONS.len()],
                "f_setuju": true,
            })
        },
    )
    .await?;

    insert_page_submissions(
        workspace_id,
        project_id,
        magang,
        2,
        SAMPLE_MAGANG_STATES,
        |index, student| {
            let skill_one = SAMPLE_MAGANG_SKILLS[index % SAMPLE_MAGANG_SKILLS.len()];
            let skill_two = SAMPLE_MAGANG_SKILLS[(index + 2) % SAMPLE_MAGANG_SKILLS.len()];
            json!({
                "f_nama": student.name,
                "f_email": format!("{}@example.test", student.email_local),
                "f_telepon": format!("08120000{:04}", 1000 + index),
                "f_divisi": SAMPLE_MAGANG_DIVISIONS[index % SAMPLE_MAGANG_DIVISIONS.len()],
                "f_mulai": SAMPLE_DATES[index % SAMPLE_DATES.len()],
                "f_durasi": format!("{}", 3 + (index % 4)),
                "f_keahlian": [skill_one, skill_two],
                "f_setuju": true,
            })
        },
    )
    .await?;

    insert_page_submissions(
        workspace_id,
        project_id,
        survei,
        4,
        SAMPLE_SURVEI_STATES,
        |index, _student| {
            let issue_one = SAMPLE_SURVEY_ISSUES[index % SAMPLE_SURVEY_ISSUES.len()];
            let issue_two = SAMPLE_SURVEY_ISSUES[(index + 2) % SAMPLE_SURVEY_ISSUES.len()];
            json!({
                "f_rating_layanan": 3 + (index % 3),
                "f_rating_fasilitas": 2 + ((index + 1) % 4),
                "f_semester": SAMPLE_SEMESTERS[index % SAMPLE_SEMESTERS.len()],
                "f_kendala": [issue_one, issue_two],
                "f_saran": SAMPLE_SURVEY_SUGGESTIONS[index % SAMPLE_SURVEY_SUGGESTIONS.len()],
                "f_setuju": true,
            })
        },
    )
    .await?;

    insert_page_submissions(
        workspace_id,
        project_id,
        seminar,
        6,
        SAMPLE_SEMINAR_STATES,
        |index, student| {
            json!({
                "f_nama": student.name,
                "f_email": format!("{}@example.test", student.email_local),
                "f_institusi": student.prodi,
                "f_sesi": SAMPLE_SEMINAR_SESSIONS[index % SAMPLE_SEMINAR_SESSIONS.len()],
                "f_tanggal_hadir": SAMPLE_DATES[(index + 2) % SAMPLE_DATES.len()],
                "f_minat": 3 + (index % 3),
                "f_setuju": true,
            })
        },
    )
    .await?;

    insert_page_submissions(
        workspace_id,
        project_id,
        organisasi,
        8,
        SAMPLE_ORGANISASI_STATES,
        |index, student| {
            let interest_one = SAMPLE_ORGANIZATION_INTERESTS[index % SAMPLE_ORGANIZATION_INTERESTS.len()];
            let interest_two = SAMPLE_ORGANIZATION_INTERESTS[(index + 3) % SAMPLE_ORGANIZATION_INTERESTS.len()];
            json!({
                "f_nama": student.name,
                "f_email": format!("{}@example.test", student.email_local),
                "f_nim": student.nim,
                "f_organisasi": SAMPLE_ORGANIZATIONS[index % SAMPLE_ORGANIZATIONS.len()],
                "f_jabatan": SAMPLE_ORGANIZATION_ROLES[index % SAMPLE_ORGANIZATION_ROLES.len()],
                "f_minat": [interest_one, interest_two],
                "f_motivasi": SAMPLE_ORGANIZATION_MOTIVATIONS[index % SAMPLE_ORGANIZATION_MOTIVATIONS.len()],
                "f_setuju": true,
            })
        },
    )
    .await?;

    insert_page_submissions(
        workspace_id,
        project_id,
        surat,
        10,
        SAMPLE_SURAT_STATES,
        |index, student| {
            json!({
                "f_nama": student.name,
                "f_nim": student.nim,
                "f_prodi": student.prodi,
                "f_semester": format!("{}", 2 + 2 * (index % 4)),
                "f_email": format!("{}@example.test", student.email_local),
                "f_keperluan": SAMPLE_SURAT_PURPOSES[index % SAMPLE_SURAT_PURPOSES.len()],
                "f_tanggal": SAMPLE_DATES[(index + 4) % SAMPLE_DATES.len()],
                "f_setuju": true,
            })
        },
    )
    .await?;

    Ok(())
}

async fn insert_page_submissions<F>(
    workspace_id: Uuid,
    project_id: Uuid,
    page: &InsertedPage,
    offset: usize,
    states: &[SampleReviewState],
    build_answers: F,
) -> Result<(), AppError>
where
    F: Fn(usize, &SampleStudent) -> Value,
{
    for (index, state) in states.iter().enumerate() {
        let state = *state;
        let student = &SAMPLE_STUDENTS[(offset + index) % SAMPLE_STUDENTS.len()];
        let raw = build_answers(index, student);
        let answers = build_submission_answers(&page.fields, &raw);
        let answers_json = serde_json::to_value(&answers).map_err(|error| AppError::Internal(error.to_string()))?;

        let submission_id = laravel::str::uuid7();
        let asset_id = page.asset_id;
        let version = 1_i32;
        let status = state.status;
        let review_stage = state.review_stage;
        let review_revision = state.review_revision;
        let review_reason = if state.review_stage == "rejected" {
            SAMPLE_REJECTION_REASONS[(index + offset) % SAMPLE_REJECTION_REASONS.len()]
        } else {
            ""
        };
        let receipt_number = sample_receipt_number();
        let fingerprint = hex::encode(Sha256::digest(format!("sample-submission:{submission_id}").as_bytes()));
        let unique_key_value = if page.settings.unique_key {
            page.settings
                .unique_field_id
                .as_deref()
                .and_then(|field_id| raw.get(field_id))
                .and_then(Value::as_str)
                .map(|value| value.trim().to_lowercase())
                .filter(|value| !value.is_empty())
        } else {
            None
        };
        let ticket_token = page.settings.ticket.then(sample_ticket_token);
        let client_ip = format!("203.0.113.{}", 10 + ((index * 17 + offset * 31) % 200));
        let user_agent = SAMPLE_USER_AGENTS[(index + offset * 2) % SAMPLE_USER_AGENTS.len()];

        let updated_age = 20 + (((index as i64 * 1_249 + offset as i64 * 3_671 + 733) % 17_000) as i32);
        let review_delay = 60 + (((index as i64 * 137 + offset as i64 * 59) % 1_800) as i32);
        let created_age = if state.review_stage == "received" {
            updated_age
        } else {
            updated_age + review_delay
        };

        db::query!(
            "INSERT INTO submissions
             (id, workspace_id, project_id, asset_id, version, status, review_stage, review_revision, review_reason,
              receipt_number, idempotency_key, fingerprint, unique_key_value, answers, client_ip, user_agent,
              ticket_token, is_sample, created_at, updated_at, anonymized_at)
             VALUES ({submission_id}, {workspace_id}, {project_id}, {asset_id}, {version}, {status}, {review_stage},
                     {review_revision}, {review_reason}, {receipt_number}, NULL, {fingerprint}, {unique_key_value},
                     {answers_json}, {client_ip}, {user_agent}, {ticket_token}, true,
                     now() - make_interval(mins => {created_age}), now() - make_interval(mins => {updated_age}), NULL)"
        )
        .insert()
        .await?;
    }
    Ok(())
}

fn build_submission_answers(fields: &[FieldDto], raw: &Value) -> BTreeMap<String, SubmissionAnswerDto> {
    let raw_map = raw.as_object();
    let mut answers = BTreeMap::new();
    for field in fields {
        if !pages::is_input_field(&field.field_type) {
            continue;
        }
        let Some(value) = raw_map.and_then(|map| map.get(&field.id)).cloned() else {
            continue;
        };
        answers.insert(
            field.id.clone(),
            SubmissionAnswerDto {
                field_id: field.id.clone(),
                field_type: field.field_type.clone(),
                label: field.label.clone(),
                value,
                pin_protected: false,
                sensitive: field.sensitive,
            },
        );
    }
    answers
}

fn sample_receipt_number() -> String {
    let year = laravel::now().year();
    let raw = laravel::str::uuid7().to_string().replace('-', "").to_ascii_uppercase();
    let suffix: String = raw.chars().take(20).collect();
    format!("RC-{year}-{suffix}")
}

fn sample_ticket_token() -> String {
    let first = laravel::str::uuid7().to_string().replace('-', "");
    let second = laravel::str::uuid7().to_string().replace('-', "");
    let mut payload = first;
    payload.push_str(&second);
    payload.truncate(43);
    format!("tt_{payload}")
}

fn sample_page_settings(
    approval: bool,
    ticket: bool,
    unique_key_field: Option<&str>,
    result_mode: &str,
    show_tracking_stages: bool,
) -> StoredPageSettings {
    StoredPageSettings {
        locale: "id".to_owned(),
        collect_responses: true,
        allow_manual: true,
        receipt: true,
        approval,
        protected: false,
        password_hash: None,
        start_at: None,
        end_at: None,
        unique_key: unique_key_field.is_some(),
        unique_field_id: unique_key_field.map(str::to_owned),
        ticket,
        show_tracking_stages,
        result_mode: result_mode.to_owned(),
        checkin_pin_hash: None,
        pin_expires: None,
        shared_report: Default::default(),
        review_criteria: Vec::new(),
        enable_quick_actions: false,
        require_ui_sign_in: false,
        google_allowed_domains: None,
        officers: Vec::new(),
        notify_officers: false,
        notify_only_on_duty: false,
        assignment_mode: "broadcast".to_owned(),
        enable_sla_tracking: false,
        sla_hours: 24,
        escalate_to_email: None,
        escalation_timeout_hours: 0,
        html_collect: false,
        html_file_name: None,
        html_source: None,
        html_fields: Vec::new(),
    }
}

fn base_field(id: &str, field_type: &str, label: &str, required: bool, sensitive: bool) -> FieldDto {
    FieldDto {
        id: id.to_owned(),
        field_type: field_type.to_owned(),
        label: label.to_owned(),
        required,
        sensitive,
        ..FieldDto::default()
    }
}

fn with_placeholder(mut field: FieldDto, placeholder: &str) -> FieldDto {
    field.placeholder = placeholder.to_owned();
    field
}

fn with_description(mut field: FieldDto, description: &str) -> FieldDto {
    field.description = description.to_owned();
    field
}

fn choice_field(id: &str, field_type: &str, label: &str, required: bool, options: &[(&str, &str)]) -> FieldDto {
    let mut field = base_field(id, field_type, label, required, false);
    field.options = options
        .iter()
        .map(|(option_id, option_label)| ChoiceDto {
            id: (*option_id).to_owned(),
            label: (*option_label).to_owned(),
        })
        .collect();
    field
}

fn beasiswa_fields() -> Vec<FieldDto> {
    vec![
        with_description(
            base_field("h_beasiswa", "heading", SAMPLE_PAGE_BEASISWA_TITLE, false, false),
            "Semua data pada formulir ini adalah data contoh (sample) dan bukan data nyata.",
        ),
        with_description(
            base_field(
                "m_info",
                "markdown",
                "Formulir ini dibuat untuk mencoba alur pendaftaran, review, dan penerbitan dokumen pada Nuralink.",
                false,
                false,
            ),
            "Gunakan nama dan email fiktif. Jangan memasukkan data pribadi nyata.",
        ),
        with_placeholder(
            base_field("f_nama", "short", "Nama Lengkap", true, false),
            "Contoh: Rani Fiktif",
        ),
        with_placeholder(
            base_field("f_email", "email", "Email Kampus", true, true),
            "nama@example.test",
        ),
        with_placeholder(base_field("f_nim", "short", "NIM", true, false), "2026001"),
        choice_field(
            "f_prodi",
            "dropdown",
            "Program Studi",
            true,
            &[
                ("ti", "Teknik Informatika"),
                ("si", "Sistem Informasi"),
                ("ak", "Akuntansi"),
                ("mn", "Manajemen"),
                ("hk", "Ilmu Hukum"),
            ],
        ),
        choice_field(
            "f_kategori",
            "dropdown",
            "Kategori Beasiswa",
            true,
            &[
                ("prestasi", "Beasiswa Prestasi"),
                ("ekonomi", "Beasiswa Ekonomi"),
                ("riset", "Beasiswa Riset"),
                ("atlet", "Beasiswa Atlet"),
            ],
        ),
        with_placeholder(base_field("f_ipk", "number", "IPK Terakhir", true, false), "3.75"),
        with_description(
            base_field("f_alasan", "paragraph", "Alasan Mendaftar", false, false),
            "Tuliskan motivasi singkat pendaftaran.",
        ),
        base_field(
            "f_setuju",
            "terms",
            "Saya menyatakan data ini adalah data contoh dan setuju diproses untuk ilustrasi.",
            true,
            false,
        ),
    ]
}

fn magang_fields() -> Vec<FieldDto> {
    vec![
        with_description(
            base_field("h_magang", "heading", SAMPLE_PAGE_MAGANG_TITLE, false, false),
            "Program magang pada formulir ini sepenuhnya fiktif.",
        ),
        base_field("f_nama", "short", "Nama Lengkap", true, false),
        base_field("f_email", "email", "Email", true, true),
        with_description(
            with_placeholder(
                base_field("f_telepon", "phone", "Nomor WhatsApp", true, false),
                "0812xxxxxxx",
            ),
            "Gunakan nomor fiktif.",
        ),
        choice_field(
            "f_divisi",
            "choice",
            "Divisi Tujuan",
            true,
            &[
                ("konten", "Konten & Publikasi"),
                ("data", "Data & Riset"),
                ("layanan", "Layanan Mahasiswa"),
            ],
        ),
        with_description(
            base_field("f_mulai", "date", "Rencana Tanggal Mulai", true, false),
            "Format tanggal: YYYY-MM-DD.",
        ),
        base_field("f_durasi", "number", "Durasi (bulan)", false, false),
        choice_field(
            "f_keahlian",
            "checkboxes",
            "Keahlian yang Dimiliki",
            false,
            &[
                ("komunikasi", "Komunikasi"),
                ("desain", "Desain Grafis"),
                ("spreadsheet", "Analisis Data"),
                ("menulis", "Penulisan"),
            ],
        ),
        base_field(
            "m_catatan",
            "markdown",
            "Magang ini adalah lowongan contoh dan tidak terhubung dengan perusahaan mana pun.",
            false,
            false,
        ),
        base_field(
            "f_setuju",
            "terms",
            "Saya menyetujui data contoh ini digunakan untuk ilustrasi.",
            true,
            false,
        ),
    ]
}

fn survei_fields() -> Vec<FieldDto> {
    vec![
        with_description(
            base_field("h_survei", "heading", SAMPLE_PAGE_SURVEI_TITLE, false, false),
            "Semua jawaban pada survei ini bersifat fiktif dan anonim.",
        ),
        base_field(
            "m_intro",
            "markdown",
            "Bantu kami menilai layanan akademik contoh dengan skala 1 sampai 5.",
            false,
            false,
        ),
        with_description(
            base_field(
                "f_rating_layanan",
                "rating",
                "Kepuasan terhadap Layanan Akademik",
                true,
                false,
            ),
            "1 = sangat tidak puas, 5 = sangat puas.",
        ),
        base_field(
            "f_rating_fasilitas",
            "rating",
            "Kepuasan terhadap Fasilitas Kampus",
            true,
            false,
        ),
        choice_field(
            "f_semester",
            "choice",
            "Semester Saat Ini",
            true,
            &[
                ("s2", "Semester 2"),
                ("s4", "Semester 4"),
                ("s6", "Semester 6"),
                ("s8", "Semester 8"),
            ],
        ),
        choice_field(
            "f_kendala",
            "checkboxes",
            "Kendala yang Pernah Ditemui",
            false,
            &[
                ("jadwal", "Jadwal Kuliah"),
                ("nilai", "Informasi Nilai"),
                ("beasiswa", "Layanan Beasiswa"),
                ("fasilitas", "Fasilitas Ruang"),
            ],
        ),
        base_field("f_saran", "paragraph", "Saran Perbaikan", false, false),
        base_field(
            "f_setuju",
            "terms",
            "Saya mengikuti survei contoh ini secara sukarela.",
            true,
            false,
        ),
    ]
}

fn seminar_fields() -> Vec<FieldDto> {
    vec![
        with_description(
            base_field("h_seminar", "heading", SAMPLE_PAGE_SEMINAR_TITLE, false, false),
            "Acara dan pendaftaran ini fiktif.",
        ),
        base_field("f_nama", "short", "Nama Lengkap", true, false),
        base_field("f_email", "email", "Email", true, true),
        base_field("f_institusi", "short", "Program Studi / Unit", true, false),
        choice_field(
            "f_sesi",
            "choice",
            "Pilih Sesi",
            true,
            &[("pagi", "Sesi Pagi (09.00)"), ("siang", "Sesi Siang (13.00)")],
        ),
        with_description(
            base_field("f_tanggal_hadir", "date", "Tanggal Rencana Hadir", true, false),
            "Format tanggal: YYYY-MM-DD.",
        ),
        base_field(
            "f_minat",
            "rating",
            "Seberapa tertarik Anda dengan topik karier?",
            false,
            false,
        ),
        base_field(
            "m_lokasi",
            "markdown",
            "Lokasi fiktif: Aula Contoh Kampus, Lantai 2.",
            false,
            false,
        ),
        base_field(
            "f_setuju",
            "terms",
            "Saya memahami acara ini adalah acara contoh.",
            true,
            false,
        ),
    ]
}

fn organisasi_fields() -> Vec<FieldDto> {
    vec![
        with_description(
            base_field("h_organisasi", "heading", SAMPLE_PAGE_ORGANISASI_TITLE, false, false),
            "Organisasi pada formulir ini fiktif.",
        ),
        base_field("f_nama", "short", "Nama Lengkap", true, false),
        base_field("f_email", "email", "Email", true, true),
        base_field("f_nim", "short", "NIM", true, false),
        choice_field(
            "f_organisasi",
            "choice",
            "Pilihan Organisasi",
            true,
            &[("bem", "BEM Contoh"), ("hmj", "HMJ Contoh"), ("ukm", "UKM Contoh")],
        ),
        choice_field(
            "f_jabatan",
            "dropdown",
            "Minat Peran",
            true,
            &[
                ("anggota", "Anggota"),
                ("sekretaris", "Sekretaris"),
                ("humas", "Hubungan Masyarakat"),
                ("logistik", "Logistik"),
            ],
        ),
        choice_field(
            "f_minat",
            "checkboxes",
            "Minat Kegiatan",
            false,
            &[
                ("kepemimpinan", "Kepemimpinan"),
                ("sosial", "Kegiatan Sosial"),
                ("olahraga", "Olahraga"),
                ("seni", "Seni"),
            ],
        ),
        base_field("f_motivasi", "paragraph", "Motivasi Bergabung", false, false),
        base_field(
            "f_setuju",
            "terms",
            "Saya bersedia mengikuti kegiatan contoh ini.",
            true,
            false,
        ),
    ]
}

fn surat_aktif_fields() -> Vec<FieldDto> {
    vec![
        with_description(
            base_field("h_surat", "heading", SAMPLE_PAGE_SURAT_TITLE, false, false),
            "Formulir dan surat ini adalah contoh fiktif.",
        ),
        base_field("f_nama", "short", "Nama Lengkap", true, false),
        base_field("f_nim", "short", "NIM", true, false),
        choice_field(
            "f_prodi",
            "dropdown",
            "Program Studi",
            true,
            &[
                ("ti", "Teknik Informatika"),
                ("si", "Sistem Informasi"),
                ("ak", "Akuntansi"),
                ("mn", "Manajemen"),
                ("hk", "Ilmu Hukum"),
            ],
        ),
        with_placeholder(base_field("f_semester", "short", "Semester", true, false), "6"),
        base_field("f_email", "email", "Email", true, true),
        with_placeholder(
            base_field("f_keperluan", "paragraph", "Keperluan Surat", true, false),
            "Contoh: pengajuan beasiswa Ekonomi",
        ),
        with_description(
            base_field("f_tanggal", "date", "Tanggal Pengajuan", true, false),
            "Format tanggal: YYYY-MM-DD.",
        ),
        base_field(
            "f_setuju",
            "terms",
            "Saya menyatakan data pada formulir contoh ini benar dan bersifat fiktif.",
            true,
            false,
        ),
    ]
}

fn sample_link_utm(campaign: &str, medium: &str) -> BTreeMap<String, String> {
    let mut utm = BTreeMap::new();
    utm.insert("source".to_owned(), "kampus-sample".to_owned());
    utm.insert("medium".to_owned(), medium.to_owned());
    utm.insert("campaign".to_owned(), campaign.to_owned());
    utm
}

#[allow(clippy::too_many_arguments)]
fn sample_link_settings(
    target: &str,
    redirect_mode: &str,
    delay_seconds: i64,
    open_in_new_tab: bool,
    utm: BTreeMap<String, String>,
    custom_title: &str,
    custom_message: &str,
    button_label: &str,
    notice_text: &str,
    og_title: &str,
    og_desc: &str,
) -> StoredLinkSettings {
    StoredLinkSettings {
        target: target.to_owned(),
        protected: false,
        password_hash: None,
        expires: None,
        utm,
        redirect_mode: redirect_mode.to_owned(),
        delay_seconds,
        status_code: 302,
        open_in_new_tab,
        custom_title: custom_title.to_owned(),
        custom_message: custom_message.to_owned(),
        button_label: button_label.to_owned(),
        notice_text: notice_text.to_owned(),
        theme_color: "feb-slate".to_owned(),
        show_branding: true,
        fallback_url: String::new(),
        max_clicks: 0,
        pass_query: true,
        og_title: og_title.to_owned(),
        og_desc: og_desc.to_owned(),
    }
}

fn sample_beasiswa_link_settings() -> StoredLinkSettings {
    sample_link_settings(
        "https://example.com/contoh-kampus/beasiswa-2026",
        "timer",
        5,
        false,
        sample_link_utm("beasiswa-contoh-2026", "shortlink"),
        SAMPLE_LINK_BEASISWA_TITLE,
        "Anda akan diarahkan ke halaman informasi beasiswa contoh di example.com.",
        "Buka Info Beasiswa",
        "Tautan ilustrasi — bukan penawaran beasiswa nyata.",
        "Info Beasiswa Contoh 2026 (Sample)",
        "Halaman contoh untuk fitur tautan pendek Nuralink.",
    )
}

fn sample_magang_link_settings() -> StoredLinkSettings {
    sample_link_settings(
        "https://example.com/contoh-kampus/magang-2026",
        "instant",
        0,
        true,
        sample_link_utm("magang-contoh-2026", "shortlink"),
        SAMPLE_LINK_MAGANG_TITLE,
        "Halaman tujuan adalah contoh magang fiktif di example.com.",
        "Buka Info Magang",
        "Tautan ilustrasi — bukan lowongan nyata.",
        "Info Magang Contoh 2026 (Sample)",
        "Contoh tautan pendek untuk pendaftaran magang fiktif.",
    )
}

fn sample_info_link_settings() -> StoredLinkSettings {
    sample_link_settings(
        "https://example.com/contoh-kampus/info",
        "timer",
        3,
        false,
        sample_link_utm("info-kampus-contoh-2026", "qr"),
        SAMPLE_LINK_INFO_TITLE,
        "Halaman tujuan berisi informasi kampus contoh yang seluruhnya fiktif.",
        "Buka Info Kampus",
        "Tautan ilustrasi untuk halaman informasi contoh.",
        "Info Kampus Contoh (Sample)",
        "Informasi kampus fiktif untuk contoh tautan dan QR.",
    )
}

fn sample_png_bytes() -> Result<Vec<u8>, AppError> {
    const WIDTH: u32 = 160;
    const HEIGHT: u32 = 100;
    let mut image = image::RgbImage::new(WIDTH, HEIGHT);
    for (x, y, pixel) in image.enumerate_pixels_mut() {
        let horizontal = x as f32 / (WIDTH - 1) as f32;
        let vertical = y as f32 / (HEIGHT - 1) as f32;
        let mut red = 16.0 + (14.0 - 16.0) * horizontal;
        let mut green = 185.0 + (165.0 - 185.0) * horizontal;
        let mut blue = 129.0 + (233.0 - 129.0) * horizontal;
        let band = ((horizontal + vertical) - 1.0).abs();
        if band < 0.12 {
            red = red * 0.75 + 255.0 * 0.25;
            green = green * 0.75 + 255.0 * 0.25;
            blue = blue * 0.75 + 255.0 * 0.25;
        }
        *pixel = image::Rgb([red as u8, green as u8, blue as u8]);
    }
    let mut bytes = Vec::new();
    let mut cursor = std::io::Cursor::new(&mut bytes);
    image
        .write_to(&mut cursor, image::ImageFormat::Png)
        .map_err(|_| AppError::InternalError)?;
    Ok(bytes)
}

fn sample_csv_bytes() -> Vec<u8> {
    let mut csv = String::from("NIM,Nama,Program Studi,Email,Status\r\n");
    for row in MAHASISWA_ROWS {
        csv.push_str(&row.join(","));
        csv.push_str("\r\n");
    }
    csv.into_bytes()
}

fn sample_txt_bytes() -> Vec<u8> {
    let text = "Panduan Data Contoh (Sample)\n\n\
Semua data dalam proyek Contoh Kampus — Data Sample adalah fiktif dan hanya untuk ilustrasi.\n\
Jangan menyalin data pribadi nyata ke dalam formulir, dataset, atau berkas contoh.\n\n\
Cara menghapus:\n\
1. Buka Pengaturan lalu pilih tab Data Sample.\n\
2. Centang konfirmasi penghapusan.\n\
3. Klik Hapus Data Contoh. Hanya data yang tercatat di registry sample yang akan dihapus.\n";
    text.as_bytes().to_vec()
}

fn sample_pdf_bytes() -> Vec<u8> {
    let stream = "BT\n/F1 18 Tf\n72 770 Td\n(Surat Edaran Contoh - Data Sample) Tj\n/F1 11 Tf\n0 -28 Td\n(Dokumen ini adalah contoh fiktif untuk fitur pustaka Nuralink.) Tj\n0 -18 Td\n(Tidak ada data pribadi nyata di dalamnya.) Tj\nET\n";
    let objects: [String; 5] = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>"
            .to_owned(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        format!("<< /Length {} >>\nstream\n{stream}endstream", stream.len()),
    ];

    let mut pdf = String::from("%PDF-1.4\n");
    let mut offsets = Vec::with_capacity(objects.len());
    for (index, body) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        pdf.push_str(&format!("{} 0 obj\n{}\nendobj\n", index + 1, body));
    }
    let xref_offset = pdf.len();
    pdf.push_str(&format!("xref\n0 {}\n", objects.len() + 1));
    pdf.push_str("0000000000 65535 f \n");
    for offset in offsets {
        pdf.push_str(&format!("{offset:010} 00000 n \n"));
    }
    pdf.push_str(&format!(
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_offset}\n%%EOF\n",
        objects.len() + 1
    ));
    pdf.into_bytes()
}

fn build_sample_library_files(ids: &[Uuid; 4]) -> Result<Vec<SampleLibraryFile>, AppError> {
    let specs: [(&'static str, Vec<u8>); 4] = [
        ("poster-beasiswa-sample.png", sample_png_bytes()?),
        ("template-data-mahasiswa-sample.csv", sample_csv_bytes()),
        ("panduan-sample.txt", sample_txt_bytes()),
        ("surat-edaran-sample.pdf", sample_pdf_bytes()),
    ];
    let mut files = Vec::with_capacity(specs.len());
    for (index, (name, data)) in specs.into_iter().enumerate() {
        if data.is_empty() {
            return Err(AppError::UnsupportedFileType);
        }
        if data.len() > library_service::MAX_LIBRARY_BYTES {
            return Err(AppError::FileTooLarge);
        }
        let id = ids[index];
        let (mime_type, extension) = library_service::detect_mime_and_extension(&data, name)?;
        files.push(SampleLibraryFile {
            id,
            name,
            mime_type,
            extension,
            data,
        });
    }
    Ok(files)
}
