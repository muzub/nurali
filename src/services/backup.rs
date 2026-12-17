use std::collections::{HashMap, HashSet};

use laravel::db::{self, ErrorKind};
use laravel::str::Uuid;
use laravel::time::{Dates, Timestamp};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::auth::{AuthUser, ROLE_SUPER_ADMIN};
use crate::dto::backup::{BackupCountsDto, BackupPreviewDto, BackupSummaryDto, RestoreBackupResultDto};
use crate::services::audit;
use crate::support::AppError;

pub const SCHEMA_VERSION: u32 = 1;
pub const RESTORE_PHRASE: &str = "RESTORE WORKSPACE";
pub const MAX_ARCHIVE_BYTES: usize = 5 * 1024 * 1024;
pub const PREVIEW_WARNINGS: [&str; 2] = [
    "Data workspace saat ini akan diganti setelah konfirmasi.",
    "Library, pengguna, role, token API, dan audit tidak tercakup dalam backup ini.",
];

#[derive(Debug, Clone)]
pub struct BackupExport {
    pub file_name: String,
    pub json: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupArchive {
    pub schema_version: u32,
    pub exported_at: String,
    pub workspace_name: String,
    #[serde(default)]
    pub summary: Value,
    pub data: BackupData,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupData {
    pub features: Vec<FeatureRow>,
    pub message_templates: Value,
    pub document_settings: Value,
    pub projects: Vec<Value>,
    pub datasets: Vec<DatasetBackupEntry>,
    pub option_lists: Vec<Value>,
    pub assets: Vec<AssetBackupEntry>,
    pub submissions: Vec<Value>,
    pub document_templates: Vec<Value>,
    #[serde(default)]
    pub issued_documents: Vec<Value>,
    #[serde(default)]
    pub sample_data_items: Vec<Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeatureRow {
    pub feature_key: String,
    pub is_enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DatasetBackupEntry {
    pub dataset: Value,
    pub versions: Vec<DatasetVersionBackupEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DatasetVersionBackupEntry {
    pub version: Value,
    pub rows: Vec<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetBackupEntry {
    pub asset: Value,
    #[serde(default)]
    pub draft: Option<Value>,
    pub published_versions: Vec<Value>,
}

struct RestorePlan {
    features_json: String,
    message_templates_json: String,
    document_settings_json: String,
    projects_json: String,
    assets_json: String,
    asset_drafts_json: String,
    asset_published_json: String,
    datasets_json: String,
    dataset_versions_json: String,
    dataset_rows_json: String,
    option_lists_json: String,
    submissions_json: String,
    document_templates_json: String,
    issued_documents_json: String,
    sample_data_items_json: String,
    active_slugs: Vec<String>,
    receipt_numbers: Vec<String>,
}

#[derive(db::FromRow)]
struct WorkspaceBackupRow {
    name: String,
    slug: String,
    message_templates: Option<String>,
    document_settings: Option<String>,
}

#[derive(db::FromRow)]
struct ChildRow {
    payload: String,
    parent_id: Uuid,
}

#[derive(db::FromRow)]
struct DatasetVersionRow {
    payload: String,
    version_id: Uuid,
    dataset_id: Uuid,
}

#[derive(db::FromRow)]
struct DatasetDataRow {
    payload: String,
    version_id: Uuid,
}

pub async fn export(auth: &AuthUser) -> Result<BackupExport, AppError> {
    ensure_super_admin(auth)?;
    let workspace_id = auth.workspace_id;

    let workspace = db::query!(
        "SELECT name, slug, message_templates::text AS message_templates,
                document_settings::text AS document_settings
         FROM workspaces
         WHERE id = {workspace_id}"
    )
    .select_one_as::<WorkspaceBackupRow>()
    .await?
    .ok_or(AppError::WorkspaceNotFound)?;

    let features = load_features(workspace_id).await?;
    let message_templates = parse_json_column(workspace.message_templates)?;
    let document_settings = parse_json_column(workspace.document_settings)?;

    let projects = export_table(
        db::query!(
            "SELECT (to_jsonb(t) - 'workspace_id')::text AS payload
             FROM projects t
             WHERE t.workspace_id = {workspace_id}
             ORDER BY t.id ASC"
        )
        .select_as::<String>()
        .await?,
    )?;
    let datasets = load_datasets(workspace_id).await?;
    let option_lists = export_table(
        db::query!(
            "SELECT (to_jsonb(t) - 'workspace_id')::text AS payload
             FROM option_lists t
             WHERE t.workspace_id = {workspace_id}
             ORDER BY t.id ASC"
        )
        .select_as::<String>()
        .await?,
    )?;
    let assets = load_assets(workspace_id).await?;
    let submissions = export_table(
        db::query!(
            "SELECT (to_jsonb(t) - 'workspace_id')::text AS payload
             FROM submissions t
             WHERE t.workspace_id = {workspace_id}
             ORDER BY t.id ASC"
        )
        .select_as::<String>()
        .await?,
    )?;
    let document_templates = export_table(
        db::query!(
            "SELECT (to_jsonb(t) - 'workspace_id')::text AS payload
             FROM document_templates t
             WHERE t.workspace_id = {workspace_id}
             ORDER BY t.id ASC"
        )
        .select_as::<String>()
        .await?,
    )?;
    let issued_documents = export_table(
        db::query!(
            "SELECT (to_jsonb(t) - 'workspace_id')::text AS payload
             FROM issued_documents t
             WHERE t.workspace_id = {workspace_id}
             ORDER BY t.id ASC"
        )
        .select_as::<String>()
        .await?,
    )?;
    let sample_data_items = export_table(
        db::query!(
            "SELECT (to_jsonb(t) - 'workspace_id')::text AS payload
             FROM sample_data_items t
             WHERE t.workspace_id = {workspace_id}
             ORDER BY t.id ASC"
        )
        .select_as::<String>()
        .await?,
    )?;

    let counts = BackupCountsDto {
        projects: len_i64(projects.len()),
        datasets: len_i64(datasets.len()),
        option_lists: len_i64(option_lists.len()),
        assets: len_i64(assets.len()),
        submissions: len_i64(submissions.len()),
        document_templates: len_i64(document_templates.len()),
        features: len_i64(features.len()),
        message_templates: len_i64(message_template_entry_count(&message_templates)),
    };

    let exported_at = laravel::now().timestamp();
    let stamp = exported_at.format("%Y%m%d-%H%M%S");
    let summary = BackupSummaryDto {
        schema_version: SCHEMA_VERSION,
        exported_at,
        workspace_name: workspace.name.clone(),
        counts,
    };
    let summary_value = serde_json::to_value(&summary).map_err(|_| AppError::InternalError)?;
    let archive = BackupArchive {
        schema_version: SCHEMA_VERSION,
        exported_at: exported_at.to_string(),
        workspace_name: workspace.name,
        summary: summary_value,
        data: BackupData {
            features,
            message_templates,
            document_settings,
            projects,
            datasets,
            option_lists,
            assets,
            submissions,
            document_templates,
            issued_documents,
            sample_data_items,
        },
    };
    let json = serde_json::to_string(&archive).map_err(|_| AppError::InternalError)?;
    let file_name = format!("nuralink-backup-{}-{stamp}.json", sanitize_file_slug(&workspace.slug));

    let _ = audit::record_for(
        auth,
        "backup_exported",
        "workspace",
        &workspace_id.to_string(),
        backup_audit_metadata(SCHEMA_VERSION, &summary.counts),
    )
    .await;

    Ok(BackupExport { file_name, json })
}

async fn load_features(workspace_id: Uuid) -> Result<Vec<FeatureRow>, AppError> {
    let raw = db::query!(
        "SELECT (to_jsonb(f) - 'workspace_id' - 'updated_at')::text AS payload
         FROM workspace_features f
         WHERE f.workspace_id = {workspace_id}
         ORDER BY f.feature_key ASC"
    )
    .select_as::<String>()
    .await?;

    export_table(raw)?
        .into_iter()
        .map(|value| serde_json::from_value::<FeatureRow>(value).map_err(|_| AppError::InternalError))
        .collect()
}

async fn load_datasets(workspace_id: Uuid) -> Result<Vec<DatasetBackupEntry>, AppError> {
    let dataset_values = export_table(
        db::query!(
            "SELECT (to_jsonb(t) - 'workspace_id')::text AS payload
             FROM datasets t
             WHERE t.workspace_id = {workspace_id}
             ORDER BY t.id ASC"
        )
        .select_as::<String>()
        .await?,
    )?;
    let version_rows = db::query!(
        "SELECT v.id AS version_id, v.dataset_id AS dataset_id,
                (to_jsonb(v) - 'dataset_id')::text AS payload
         FROM dataset_versions v
         JOIN datasets d ON d.id = v.dataset_id
         WHERE d.workspace_id = {workspace_id}
         ORDER BY v.dataset_id ASC, v.version ASC, v.id ASC"
    )
    .select_as::<DatasetVersionRow>()
    .await?;
    let data_rows = db::query!(
        "SELECT (to_jsonb(r) - 'version_id')::text AS payload, r.version_id AS version_id
         FROM dataset_rows r
         JOIN dataset_versions v ON v.id = r.version_id
         JOIN datasets d ON d.id = v.dataset_id
         WHERE d.workspace_id = {workspace_id}
         ORDER BY r.version_id ASC, r.id ASC"
    )
    .select_as::<DatasetDataRow>()
    .await?;

    let mut rows_by_version: HashMap<Uuid, Vec<Value>> = HashMap::new();
    for row in data_rows {
        rows_by_version
            .entry(row.version_id)
            .or_default()
            .push(parse_json(&row.payload)?);
    }
    let mut versions_by_dataset: HashMap<Uuid, Vec<DatasetVersionBackupEntry>> = HashMap::new();
    for row in version_rows {
        let rows = rows_by_version.remove(&row.version_id).unwrap_or_default();
        versions_by_dataset
            .entry(row.dataset_id)
            .or_default()
            .push(DatasetVersionBackupEntry {
                version: parse_json(&row.payload)?,
                rows,
            });
    }

    let mut datasets = Vec::with_capacity(dataset_values.len());
    for dataset in dataset_values {
        let dataset_id = value_id(&dataset)?;
        let versions = versions_by_dataset.remove(&dataset_id).unwrap_or_default();
        datasets.push(DatasetBackupEntry { dataset, versions });
    }
    Ok(datasets)
}

async fn load_assets(workspace_id: Uuid) -> Result<Vec<AssetBackupEntry>, AppError> {
    let asset_values = export_table(
        db::query!(
            "SELECT (to_jsonb(t) - 'workspace_id')::text AS payload
             FROM assets t
             WHERE t.workspace_id = {workspace_id}
             ORDER BY t.id ASC"
        )
        .select_as::<String>()
        .await?,
    )?;
    let draft_rows = db::query!(
        "SELECT (to_jsonb(d) - 'asset_id')::text AS payload, d.asset_id AS parent_id
         FROM asset_drafts d
         JOIN assets a ON a.id = d.asset_id
         WHERE a.workspace_id = {workspace_id}"
    )
    .select_as::<ChildRow>()
    .await?;
    let mut drafts_by_asset: HashMap<Uuid, Value> = HashMap::new();
    for row in draft_rows {
        drafts_by_asset.insert(row.parent_id, parse_json(&row.payload)?);
    }
    let published_rows = db::query!(
        "SELECT (to_jsonb(v) - 'asset_id')::text AS payload, v.asset_id AS parent_id
         FROM asset_published_versions v
         JOIN assets a ON a.id = v.asset_id
         WHERE a.workspace_id = {workspace_id}
         ORDER BY v.asset_id ASC, v.version ASC, v.id ASC"
    )
    .select_as::<ChildRow>()
    .await?;
    let mut versions_by_asset: HashMap<Uuid, Vec<Value>> = HashMap::new();
    for row in published_rows {
        versions_by_asset
            .entry(row.parent_id)
            .or_default()
            .push(parse_json(&row.payload)?);
    }

    let mut assets = Vec::with_capacity(asset_values.len());
    for asset in asset_values {
        let asset_id = value_id(&asset)?;
        let draft = drafts_by_asset.remove(&asset_id);
        let published_versions = versions_by_asset.remove(&asset_id).unwrap_or_default();
        assets.push(AssetBackupEntry {
            asset,
            draft,
            published_versions,
        });
    }
    Ok(assets)
}

pub async fn preview(auth: &AuthUser, backup: Value) -> Result<BackupPreviewDto, AppError> {
    ensure_super_admin(auth)?;
    let archive = parse_archive(backup)?;
    let summary = archive_summary(&archive)?;
    let _plan = build_restore_plan(&archive)?;

    Ok(BackupPreviewDto {
        summary,
        warnings: PREVIEW_WARNINGS.iter().map(|warning| (*warning).to_owned()).collect(),
    })
}

pub async fn restore(
    auth: &AuthUser,
    backup: Value,
    acknowledge: bool,
    phrase: &str,
) -> Result<RestoreBackupResultDto, AppError> {
    ensure_super_admin(auth)?;
    let archive = parse_archive(backup)?;
    let summary = archive_summary(&archive)?;
    let plan = build_restore_plan(&archive)?;

    if !acknowledge {
        return Err(AppError::Validation {
            field: "acknowledge",
            message: "confirm that the current workspace data will be replaced".to_owned(),
        });
    }
    if phrase != RESTORE_PHRASE {
        return Err(AppError::Validation {
            field: "phrase",
            message: "type RESTORE WORKSPACE to confirm the restore".to_owned(),
        });
    }

    let workspace_id = auth.workspace_id;
    let actor_id = auth.id;
    check_global_conflicts(workspace_id, &plan).await?;

    let outcome: laravel::Result<()> = db::transaction(async |_| {
        restore_in_transaction(&plan, workspace_id, actor_id).await?;
        Ok(())
    })
    .await;
    if let Err(error) = outcome {
        return Err(map_restore_db_error(error));
    }

    let _ = audit::record_for(
        auth,
        "backup_restored",
        "workspace",
        &workspace_id.to_string(),
        backup_audit_metadata(archive.schema_version, &summary.counts),
    )
    .await;

    Ok(RestoreBackupResultDto {
        restored: true,
        summary,
    })
}

async fn check_global_conflicts(workspace_id: Uuid, plan: &RestorePlan) -> Result<(), AppError> {
    if !plan.active_slugs.is_empty() {
        let slugs = plan.active_slugs.clone();
        let conflict: Option<String> = db::query!(
            "SELECT apv.slug
             FROM asset_published_versions apv
             JOIN assets a ON a.id = apv.asset_id
             WHERE apv.status = 'active' AND apv.slug IN ({...slugs}) AND a.workspace_id <> {workspace_id}
             LIMIT 1"
        )
        .select_one_as::<String>()
        .await?;
        if conflict.is_some() {
            return Err(invalid("slug is already in use in another workspace"));
        }
    }

    if !plan.receipt_numbers.is_empty() {
        let receipts = plan.receipt_numbers.clone();
        let conflict: Option<String> = db::query!(
            "SELECT receipt_number
             FROM submissions
             WHERE receipt_number IN ({...receipts}) AND workspace_id <> {workspace_id}
             LIMIT 1"
        )
        .select_one_as::<String>()
        .await?;
        if conflict.is_some() {
            return Err(invalid(
                "submission receipt number is already in use in another workspace",
            ));
        }
    }

    Ok(())
}

async fn restore_in_transaction(plan: &RestorePlan, workspace_id: Uuid, actor_id: Uuid) -> laravel::Result<()> {
    let _lock: Option<Uuid> = db::query!("SELECT id FROM workspaces WHERE id = {workspace_id} FOR UPDATE")
        .select_one_as::<Uuid>()
        .await?;

    // Analytics, export jobs, and project assignments are not part of the archive, but they
    // reference content rows that are replaced below. Snapshot them so rows belonging to
    // restored assets and projects survive the delete/reinsert cycle.
    let membership_snapshot: String = db::query!(
        "SELECT COALESCE(jsonb_agg(to_jsonb(pm)), '[]'::jsonb)::text
         FROM project_memberships pm
         WHERE pm.workspace_id = {workspace_id}"
    )
    .select_one_as::<String>()
    .await?
    .unwrap_or_else(|| "[]".to_owned());
    let traffic_snapshot: String = db::query!(
        "SELECT COALESCE(jsonb_agg(to_jsonb(te)), '[]'::jsonb)::text
         FROM traffic_events te
         WHERE te.workspace_id = {workspace_id}"
    )
    .select_one_as::<String>()
    .await?
    .unwrap_or_else(|| "[]".to_owned());
    let export_snapshot: String = db::query!(
        "SELECT COALESCE(jsonb_agg(to_jsonb(ej)), '[]'::jsonb)::text
         FROM export_jobs ej
         WHERE ej.workspace_id = {workspace_id}"
    )
    .select_one_as::<String>()
    .await?
    .unwrap_or_else(|| "[]".to_owned());

    db::query!("DELETE FROM issued_documents WHERE workspace_id = {workspace_id}")
        .delete()
        .await?;
    db::query!("DELETE FROM submissions WHERE workspace_id = {workspace_id}")
        .delete()
        .await?;
    db::query!("DELETE FROM document_templates WHERE workspace_id = {workspace_id}")
        .delete()
        .await?;
    db::query!("DELETE FROM assets WHERE workspace_id = {workspace_id}")
        .delete()
        .await?;
    db::query!("DELETE FROM datasets WHERE workspace_id = {workspace_id}")
        .delete()
        .await?;
    db::query!("DELETE FROM option_lists WHERE workspace_id = {workspace_id}")
        .delete()
        .await?;
    db::query!("DELETE FROM projects WHERE workspace_id = {workspace_id}")
        .delete()
        .await?;
    db::query!("DELETE FROM workspace_features WHERE workspace_id = {workspace_id}")
        .delete()
        .await?;
    db::query!("DELETE FROM sample_data_items WHERE workspace_id = {workspace_id}")
        .delete()
        .await?;

    let features_json = plan.features_json.as_str();
    db::query!(
        "INSERT INTO workspace_features (workspace_id, feature_key, is_enabled, updated_at)
         SELECT {workspace_id}, r.feature_key, r.is_enabled, clock_timestamp()
         FROM jsonb_populate_recordset(NULL::workspace_features, {features_json}::jsonb) r"
    )
    .insert()
    .await?;

    let projects_json = plan.projects_json.as_str();
    db::query!(
        "INSERT INTO projects (id, workspace_id, name, description, color, is_archived, created_at, updated_at)
         SELECT r.id, {workspace_id}, r.name, r.description, r.color, r.is_archived, r.created_at, r.updated_at
         FROM jsonb_populate_recordset(NULL::projects, {projects_json}::jsonb) r"
    )
    .insert()
    .await?;

    let membership_rows = membership_snapshot.as_str();
    db::query!(
        "INSERT INTO project_memberships (project_id, user_id, workspace_id, assigned_at)
         SELECT r.project_id, r.user_id, {workspace_id}, r.assigned_at
         FROM jsonb_populate_recordset(NULL::project_memberships, {membership_rows}::jsonb) r
         WHERE r.workspace_id = {workspace_id}
           AND EXISTS (SELECT 1 FROM projects p WHERE p.id = r.project_id AND p.workspace_id = {workspace_id})
           AND EXISTS (SELECT 1 FROM users u WHERE u.id = r.user_id)"
    )
    .insert()
    .await?;

    let assets_json = plan.assets_json.as_str();
    db::query!(
        "INSERT INTO assets
         (id, workspace_id, project_id, owner_id, type, title, description, slug, status, color,
          revision, clicks, views, created_at, updated_at, deleted_at)
         SELECT r.id, {workspace_id}, r.project_id,
                COALESCE((SELECT u.id FROM users u JOIN memberships m ON m.user_id = u.id AND m.workspace_id = {workspace_id} WHERE u.id = r.owner_id), {actor_id}),
                r.type, r.title, r.description, r.slug, r.status, r.color, r.revision, r.clicks, r.views,
                r.created_at, r.updated_at, r.deleted_at
         FROM jsonb_populate_recordset(NULL::assets, {assets_json}::jsonb) r"
    )
    .insert()
    .await?;

    let asset_drafts_json = plan.asset_drafts_json.as_str();
    db::query!(
        "INSERT INTO asset_drafts (asset_id, link, revision, updated_by, updated_at, fields, settings)
         SELECT r.asset_id, r.link, r.revision,
                COALESCE((SELECT u.id FROM users u JOIN memberships m ON m.user_id = u.id AND m.workspace_id = {workspace_id} WHERE u.id = r.updated_by), {actor_id}),
                r.updated_at, r.fields, r.settings
         FROM jsonb_populate_recordset(NULL::asset_drafts, {asset_drafts_json}::jsonb) r"
    )
    .insert()
    .await?;

    let asset_published_json = plan.asset_published_json.as_str();
    db::query!(
        "INSERT INTO asset_published_versions
         (id, asset_id, version, title, description, slug, link_snapshot, published_by, published_at,
          status, fields_snapshot, settings_snapshot)
         SELECT r.id, r.asset_id, r.version, r.title, r.description, r.slug, r.link_snapshot,
                COALESCE((SELECT u.id FROM users u JOIN memberships m ON m.user_id = u.id AND m.workspace_id = {workspace_id} WHERE u.id = r.published_by), {actor_id}),
                r.published_at, r.status, r.fields_snapshot, r.settings_snapshot
         FROM jsonb_populate_recordset(NULL::asset_published_versions, {asset_published_json}::jsonb) r"
    )
    .insert()
    .await?;

    let datasets_json = plan.datasets_json.as_str();
    db::query!(
        "INSERT INTO datasets
         (id, workspace_id, project_id, title, description, key_column, columns, version, archived,
          row_count, created_by, created_at, updated_at)
         SELECT r.id, {workspace_id}, r.project_id, r.title, r.description, r.key_column, r.columns,
                r.version, r.archived, r.row_count,
                COALESCE((SELECT u.id FROM users u JOIN memberships m ON m.user_id = u.id AND m.workspace_id = {workspace_id} WHERE u.id = r.created_by), {actor_id}),
                r.created_at, r.updated_at
         FROM jsonb_populate_recordset(NULL::datasets, {datasets_json}::jsonb) r"
    )
    .insert()
    .await?;

    let dataset_versions_json = plan.dataset_versions_json.as_str();
    db::query!(
        "INSERT INTO dataset_versions (id, dataset_id, version, key_column, columns, row_count, created_by, created_at)
         SELECT r.id, r.dataset_id, r.version, r.key_column, r.columns, r.row_count,
                COALESCE((SELECT u.id FROM users u JOIN memberships m ON m.user_id = u.id AND m.workspace_id = {workspace_id} WHERE u.id = r.created_by), {actor_id}),
                r.created_at
         FROM jsonb_populate_recordset(NULL::dataset_versions, {dataset_versions_json}::jsonb) r"
    )
    .insert()
    .await?;

    let dataset_rows_json = plan.dataset_rows_json.as_str();
    db::query!(
        "INSERT INTO dataset_rows (id, version_id, key_value, data)
         SELECT r.id, r.version_id, r.key_value, r.data
         FROM jsonb_populate_recordset(NULL::dataset_rows, {dataset_rows_json}::jsonb) r"
    )
    .insert()
    .await?;
    // Explicit ids bypass the sequence, so advance it to avoid collisions on later inserts.
    let _: Option<i64> = db::query!(
        "SELECT setval(pg_get_serial_sequence('dataset_rows', 'id'),
                        COALESCE((SELECT max(id) FROM dataset_rows), 1),
                        EXISTS (SELECT 1 FROM dataset_rows))"
    )
    .scalar::<i64>()
    .await?;

    let option_lists_json = plan.option_lists_json.as_str();
    db::query!(
        "INSERT INTO option_lists (id, workspace_id, project_id, name, options, publication, created_at, updated_at)
         SELECT r.id, {workspace_id}, r.project_id, r.name, r.options, r.publication, r.created_at, r.updated_at
         FROM jsonb_populate_recordset(NULL::option_lists, {option_lists_json}::jsonb) r"
    )
    .insert()
    .await?;

    let submissions_json = plan.submissions_json.as_str();
    db::query!(
        "INSERT INTO submissions
         (id, workspace_id, project_id, asset_id, version, status, review_stage, review_revision, review_reason,
          receipt_number, idempotency_key, fingerprint, unique_key_value, answers, client_ip, user_agent,
          ticket_token, is_sample, created_at, updated_at, anonymized_at)
         SELECT r.id, {workspace_id}, r.project_id, r.asset_id, r.version, r.status, r.review_stage,
                r.review_revision, r.review_reason, r.receipt_number, r.idempotency_key, r.fingerprint,
                r.unique_key_value, r.answers, r.client_ip, r.user_agent, r.ticket_token, r.is_sample,
                r.created_at, r.updated_at, r.anonymized_at
         FROM jsonb_populate_recordset(NULL::submissions, {submissions_json}::jsonb) r"
    )
    .insert()
    .await?;

    let document_templates_json = plan.document_templates_json.as_str();
    db::query!(
        "INSERT INTO document_templates
         (id, workspace_id, asset_id, owner_id, name, purpose, is_default, is_active, priority, match_rule,
          page_size, font_family, font_size_pt, margins_mm, default_number_pattern, letterhead,
          letterhead_source, date_locale, required_fields, blocks, revision, created_at, updated_at,
          deleted_at, deleted_by, updated_by)
         SELECT r.id, {workspace_id}, r.asset_id,
                COALESCE((SELECT u.id FROM users u JOIN memberships m ON m.user_id = u.id AND m.workspace_id = {workspace_id} WHERE u.id = r.owner_id), {actor_id}),
                r.name, r.purpose, r.is_default, r.is_active, r.priority, r.match_rule, r.page_size,
                r.font_family, r.font_size_pt, r.margins_mm, r.default_number_pattern, r.letterhead,
                r.letterhead_source, r.date_locale, r.required_fields, r.blocks, r.revision,
                r.created_at, r.updated_at, r.deleted_at,
                (SELECT u.id FROM users u JOIN memberships m ON m.user_id = u.id AND m.workspace_id = {workspace_id} WHERE u.id = r.deleted_by),
                COALESCE((SELECT u.id FROM users u JOIN memberships m ON m.user_id = u.id AND m.workspace_id = {workspace_id} WHERE u.id = r.updated_by), {actor_id})
         FROM jsonb_populate_recordset(NULL::document_templates, {document_templates_json}::jsonb) r"
    )
    .insert()
    .await?;

    let issued_documents_json = plan.issued_documents_json.as_str();
    db::query!(
        "INSERT INTO issued_documents
         (id, workspace_id, asset_id, submission_id, document_template_id, template_name, letter_number,
          letter_date, issue_city, signer_name, signer_nip, signer_title, format, issued_by,
          issued_by_name, issued_at, metadata)
         SELECT r.id, {workspace_id}, r.asset_id, r.submission_id, r.document_template_id, r.template_name,
                r.letter_number, r.letter_date, r.issue_city, r.signer_name, r.signer_nip, r.signer_title,
                r.format, (SELECT u.id FROM users u JOIN memberships m ON m.user_id = u.id AND m.workspace_id = {workspace_id} WHERE u.id = r.issued_by), r.issued_by_name,
                r.issued_at, r.metadata
         FROM jsonb_populate_recordset(NULL::issued_documents, {issued_documents_json}::jsonb) r"
    )
    .insert()
    .await?;

    let sample_data_items_json = plan.sample_data_items_json.as_str();
    db::query!(
        "INSERT INTO sample_data_items (id, workspace_id, entity_type, entity_id, label, created_at)
         SELECT r.id, {workspace_id}, r.entity_type, r.entity_id, r.label, r.created_at
         FROM jsonb_populate_recordset(NULL::sample_data_items, {sample_data_items_json}::jsonb) r"
    )
    .insert()
    .await?;

    let message_templates_json = plan.message_templates_json.as_str();
    let document_settings_json = plan.document_settings_json.as_str();
    db::query!(
        "UPDATE workspaces
         SET message_templates = {message_templates_json}::jsonb,
             document_settings = {document_settings_json}::jsonb,
             updated_at = clock_timestamp()
         WHERE id = {workspace_id}"
    )
    .update()
    .await?;

    let traffic_rows = traffic_snapshot.as_str();
    db::query!(
        "INSERT INTO traffic_events
         (id, workspace_id, project_id, asset_id, event_type, target_url, block_id, channel, device,
          browser, os, referrer, ip_hash, source, created_at)
         SELECT r.id, {workspace_id}, p.id, r.asset_id, r.event_type, r.target_url, r.block_id, r.channel,
                r.device, r.browser, r.os, r.referrer, r.ip_hash, r.source, r.created_at
         FROM jsonb_populate_recordset(NULL::traffic_events, {traffic_rows}::jsonb) r
         LEFT JOIN projects p ON p.id = r.project_id AND p.workspace_id = {workspace_id}
         WHERE r.workspace_id = {workspace_id}
           AND EXISTS (SELECT 1 FROM assets a WHERE a.id = r.asset_id AND a.workspace_id = {workspace_id})"
    )
    .insert()
    .await?;

    let export_rows = export_snapshot.as_str();
    db::query!(
        "INSERT INTO export_jobs
         (id, workspace_id, project_id, asset_id, requester_id, format, status, download_token,
          storage_path, file_name, file_size, row_count, error_message, expires_at, created_at,
          updated_at, status_filter, date_from, date_to, include_sensitive, fields_snapshot)
         SELECT r.id, {workspace_id},
                CASE WHEN EXISTS (
                    SELECT 1 FROM projects p WHERE p.id = r.project_id AND p.workspace_id = {workspace_id}
                ) THEN r.project_id ELSE NULL END,
                r.asset_id, r.requester_id, r.format, r.status, r.download_token, r.storage_path,
                r.file_name, r.file_size, r.row_count, r.error_message, r.expires_at, r.created_at,
                r.updated_at, r.status_filter, r.date_from, r.date_to, r.include_sensitive, r.fields_snapshot
         FROM jsonb_populate_recordset(NULL::export_jobs, {export_rows}::jsonb) r
         WHERE r.workspace_id = {workspace_id}
           AND EXISTS (SELECT 1 FROM assets a WHERE a.id = r.asset_id AND a.workspace_id = {workspace_id})"
    )
    .insert()
    .await?;

    Ok(())
}

fn parse_archive(value: Value) -> Result<BackupArchive, AppError> {
    let serialized_size = serde_json::to_string(&value)
        .map_err(|_| invalid("invalid backup archive"))?
        .len();
    if serialized_size > MAX_ARCHIVE_BYTES {
        return Err(invalid("backup file is too large (max 5 MB)"));
    }

    let archive: BackupArchive =
        serde_json::from_value(value).map_err(|error| invalid(format!("invalid backup archive: {error}")))?;
    if archive.schema_version != SCHEMA_VERSION {
        return Err(invalid(format!(
            "unsupported backup schema version: {}",
            archive.schema_version
        )));
    }
    Ok(archive)
}

fn archive_summary(archive: &BackupArchive) -> Result<BackupSummaryDto, AppError> {
    let exported_at: Timestamp = archive
        .exported_at
        .trim()
        .parse()
        .map_err(|_| invalid("exported_at must be a valid RFC 3339 timestamp"))?;
    let workspace_name = archive.workspace_name.trim();
    if workspace_name.is_empty() {
        return Err(invalid("workspace_name is required"));
    }
    if workspace_name.chars().count() > 255 {
        return Err(invalid("workspace_name is too long"));
    }
    validate_settings_json(&archive.data.message_templates, "message_templates")?;
    validate_settings_json(&archive.data.document_settings, "document_settings")?;

    let counts = BackupCountsDto {
        projects: len_i64(archive.data.projects.len()),
        datasets: len_i64(archive.data.datasets.len()),
        option_lists: len_i64(archive.data.option_lists.len()),
        assets: len_i64(archive.data.assets.len()),
        submissions: len_i64(archive.data.submissions.len()),
        document_templates: len_i64(archive.data.document_templates.len()),
        features: len_i64(archive.data.features.len()),
        message_templates: len_i64(message_template_entry_count(&archive.data.message_templates)),
    };

    Ok(BackupSummaryDto {
        schema_version: archive.schema_version,
        exported_at,
        workspace_name: workspace_name.to_owned(),
        counts,
    })
}

fn build_restore_plan(archive: &BackupArchive) -> Result<RestorePlan, AppError> {
    let data = &archive.data;

    let mut feature_keys = HashSet::new();
    for feature in &data.features {
        let key = feature.feature_key.as_str();
        if key.trim().is_empty() || key != key.trim() || key.chars().count() > 64 {
            return Err(invalid("feature key is invalid"));
        }
        if !feature_keys.insert(key.to_owned()) {
            return Err(invalid(format!("backup contains duplicate feature: {key}")));
        }
    }
    let features_json = to_json_string(&data.features)?;
    let message_templates_json = normalized_settings_json(&data.message_templates, "message_templates")?;
    let document_settings_json = normalized_settings_json(&data.document_settings, "document_settings")?;

    let mut project_ids = HashSet::new();
    for row in &data.projects {
        let map = row_object(row, "project")?;
        let id = row_uuid(&map, "id", "project")?;
        ensure_unique_id(&mut project_ids, id, "project")?;
    }

    for row in &data.option_lists {
        let map = row_object(row, "option list")?;
        let _id = row_uuid(&map, "id", "option list")?;
        check_project_ref(&map, "option list", &project_ids, true)?;
    }

    let mut dataset_ids = HashSet::new();
    let mut dataset_version_ids = HashSet::new();
    let mut dataset_versions_rows = Vec::new();
    let mut dataset_data_rows = Vec::new();
    for entry in &data.datasets {
        let dataset_obj = row_object(&entry.dataset, "dataset")?;
        let dataset_id = row_uuid(&dataset_obj, "id", "dataset")?;
        ensure_unique_id(&mut dataset_ids, dataset_id, "dataset")?;
        check_project_ref(&dataset_obj, "dataset", &project_ids, true)?;
        for version_entry in &entry.versions {
            let mut version_obj = row_object(&version_entry.version, "dataset version")?;
            let version_id = row_uuid(&version_obj, "id", "dataset version")?;
            ensure_unique_id(&mut dataset_version_ids, version_id, "dataset version")?;
            version_obj.insert("dataset_id".to_owned(), Value::String(dataset_id.to_string()));
            dataset_versions_rows.push(Value::Object(version_obj));
            for row in &version_entry.rows {
                let mut data_obj = row_object(row, "dataset row")?;
                data_obj.insert("version_id".to_owned(), Value::String(version_id.to_string()));
                dataset_data_rows.push(Value::Object(data_obj));
            }
        }
    }

    let mut asset_rows = Vec::with_capacity(data.assets.len());
    let mut asset_draft_rows = Vec::new();
    let mut asset_published_rows = Vec::new();
    let mut asset_ids = HashSet::new();
    let mut published_ids = HashSet::new();
    let mut active_slugs = Vec::new();
    let mut seen_active_slugs = HashSet::new();
    for entry in &data.assets {
        let asset_obj = row_object(&entry.asset, "asset")?;
        let asset_id = row_uuid(&asset_obj, "id", "asset")?;
        ensure_unique_id(&mut asset_ids, asset_id, "asset")?;
        check_project_ref(&asset_obj, "asset", &project_ids, false)?;
        asset_rows.push(Value::Object(asset_obj));
        if let Some(draft_value) = &entry.draft {
            let mut draft_obj = row_object(draft_value, "asset draft")?;
            draft_obj.insert("asset_id".to_owned(), Value::String(asset_id.to_string()));
            asset_draft_rows.push(Value::Object(draft_obj));
        }
        for version_value in &entry.published_versions {
            let mut version_obj = row_object(version_value, "asset published version")?;
            let version_id = row_uuid(&version_obj, "id", "asset published version")?;
            ensure_unique_id(&mut published_ids, version_id, "asset published version")?;
            if version_obj.get("status").and_then(Value::as_str) == Some("active") {
                let slug = version_obj
                    .get("slug")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .unwrap_or("");
                if slug.is_empty() {
                    return Err(invalid("active published version requires a slug"));
                }
                if !seen_active_slugs.insert(slug.to_owned()) {
                    return Err(invalid(format!(
                        "backup contains duplicate active published slug: {slug}"
                    )));
                }
                active_slugs.push(slug.to_owned());
            }
            version_obj.insert("asset_id".to_owned(), Value::String(asset_id.to_string()));
            asset_published_rows.push(Value::Object(version_obj));
        }
    }

    let mut submission_ids = HashSet::new();
    let mut receipt_numbers = Vec::new();
    let mut seen_receipts = HashSet::new();
    for row in &data.submissions {
        let map = row_object(row, "submission")?;
        let id = row_uuid(&map, "id", "submission")?;
        ensure_unique_id(&mut submission_ids, id, "submission")?;
        let asset_id = row_uuid(&map, "asset_id", "submission")?;
        if !asset_ids.contains(&asset_id) {
            return Err(invalid("submission references an asset that is not in the backup"));
        }
        check_project_ref(&map, "submission", &project_ids, true)?;
        if let Some(receipt) = map.get("receipt_number").and_then(Value::as_str) {
            if !seen_receipts.insert(receipt.to_owned()) {
                return Err(invalid(format!(
                    "backup contains duplicate submission receipt number: {receipt}"
                )));
            }
            receipt_numbers.push(receipt.to_owned());
        }
    }

    let mut document_template_ids = HashSet::new();
    for row in &data.document_templates {
        let map = row_object(row, "document template")?;
        let id = row_uuid(&map, "id", "document template")?;
        ensure_unique_id(&mut document_template_ids, id, "document template")?;
        let asset_id = row_uuid(&map, "asset_id", "document template")?;
        if !asset_ids.contains(&asset_id) {
            return Err(invalid(
                "document template references an asset that is not in the backup",
            ));
        }
    }

    for row in &data.issued_documents {
        let map = row_object(row, "issued document")?;
        let _id = row_uuid(&map, "id", "issued document")?;
        let asset_id = row_uuid(&map, "asset_id", "issued document")?;
        if !asset_ids.contains(&asset_id) {
            return Err(invalid("issued document references an asset that is not in the backup"));
        }
        let submission_id = row_uuid(&map, "submission_id", "issued document")?;
        if !submission_ids.contains(&submission_id) {
            return Err(invalid(
                "issued document references a submission that is not in the backup",
            ));
        }
        match map.get("document_template_id") {
            None | Some(Value::Null) => {}
            Some(Value::String(raw)) => {
                let template_id = Uuid::parse_str(raw.trim())
                    .map_err(|_| invalid("issued document document_template_id is invalid"))?;
                if !document_template_ids.contains(&template_id) {
                    return Err(invalid(
                        "issued document references a document template that is not in the backup",
                    ));
                }
            }
            Some(_) => return Err(invalid("issued document document_template_id is invalid")),
        }
    }

    for row in &data.sample_data_items {
        let map = row_object(row, "sample data item")?;
        let _id = row_uuid(&map, "id", "sample data item")?;
    }

    Ok(RestorePlan {
        features_json,
        message_templates_json,
        document_settings_json,
        projects_json: to_json_string(&data.projects)?,
        assets_json: to_json_string(&asset_rows)?,
        asset_drafts_json: to_json_string(&asset_draft_rows)?,
        asset_published_json: to_json_string(&asset_published_rows)?,
        datasets_json: to_json_string(&data.datasets.iter().map(|e| &e.dataset).collect::<Vec<_>>())?,
        dataset_versions_json: to_json_string(&dataset_versions_rows)?,
        dataset_rows_json: to_json_string(&dataset_data_rows)?,
        option_lists_json: to_json_string(&data.option_lists)?,
        submissions_json: to_json_string(&data.submissions)?,
        document_templates_json: to_json_string(&data.document_templates)?,
        issued_documents_json: to_json_string(&data.issued_documents)?,
        sample_data_items_json: to_json_string(&data.sample_data_items)?,
        active_slugs,
        receipt_numbers,
    })
}

fn map_restore_db_error(error: laravel::Error) -> AppError {
    if let Some(db_error) = error.downcast_ref::<db::DatabaseError>()
        && let Some(server) = db_error.as_server_error()
    {
        match server.kind {
            ErrorKind::UniqueViolation => {
                let constraint = server.constraint.as_deref().unwrap_or("");
                let message = if constraint.contains("uq_asset_published_active_slug") {
                    "slug is already in use in another workspace"
                } else if constraint.contains("receipt_number") {
                    "submission receipt number conflicts with existing data"
                } else {
                    "backup conflicts with existing workspace data"
                };
                return invalid(message);
            }
            ErrorKind::ForeignKeyViolation => {
                return invalid("backup contains references to data that does not exist");
            }
            ErrorKind::CheckViolation | ErrorKind::NotNullViolation => {
                return invalid("backup contains invalid or incomplete data");
            }
            _ => {}
        }
        if server.code.as_deref().is_some_and(|code| code.starts_with("22")) {
            return invalid("backup contains invalid or incomplete data");
        }
    }

    tracing::error!(%error, "backup restore failed");
    AppError::InternalError
}

pub fn ensure_super_admin(auth: &AuthUser) -> Result<(), AppError> {
    if auth.role_id == ROLE_SUPER_ADMIN {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

fn invalid(message: impl Into<String>) -> AppError {
    AppError::Validation {
        field: "backup",
        message: message.into(),
    }
}

fn backup_audit_metadata(schema_version: u32, counts: &BackupCountsDto) -> Value {
    json!({
        "schema_version": schema_version,
        "projects": counts.projects,
        "datasets": counts.datasets,
        "option_lists": counts.option_lists,
        "assets": counts.assets,
        "submissions": counts.submissions,
        "document_templates": counts.document_templates,
        "features": counts.features,
        "message_templates": counts.message_templates,
    })
}

fn len_i64(len: usize) -> i64 {
    i64::try_from(len).unwrap_or(i64::MAX)
}

fn message_template_entry_count(value: &Value) -> usize {
    value.get("templates").and_then(Value::as_array).map_or(0, Vec::len)
}

fn validate_settings_json(value: &Value, field: &str) -> Result<(), AppError> {
    match value {
        Value::Object(_) | Value::Null => Ok(()),
        _ => Err(invalid(format!("{field} must be a JSON object or null"))),
    }
}

fn normalized_settings_json(value: &Value, field: &str) -> Result<String, AppError> {
    match value {
        Value::Null => Ok("{}".to_owned()),
        Value::Object(_) => serde_json::to_string(value).map_err(|_| AppError::InternalError),
        _ => Err(invalid(format!("{field} must be a JSON object or null"))),
    }
}

fn parse_json_column(raw: Option<String>) -> Result<Value, AppError> {
    match raw {
        Some(text) if !text.trim().is_empty() => {
            let value: Value = serde_json::from_str(&text).map_err(|_| AppError::InternalError)?;
            Ok(match value {
                Value::Null => json!({}),
                other => other,
            })
        }
        _ => Ok(json!({})),
    }
}

fn parse_json(raw: &str) -> Result<Value, AppError> {
    serde_json::from_str(raw).map_err(|_| AppError::InternalError)
}

fn export_table(raw: Vec<String>) -> Result<Vec<Value>, AppError> {
    raw.iter().map(|row| parse_json(row)).collect()
}

fn to_json_string<T: Serialize + ?Sized>(value: &T) -> Result<String, AppError> {
    serde_json::to_string(value).map_err(|_| AppError::InternalError)
}

fn value_id(value: &Value) -> Result<Uuid, AppError> {
    value
        .get("id")
        .and_then(Value::as_str)
        .and_then(|raw| Uuid::parse_str(raw.trim()).ok())
        .ok_or(AppError::InternalError)
}

fn sanitize_file_slug(slug: &str) -> String {
    let sanitized: String = slug
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || character == '-' || character == '_' {
                character
            } else {
                '-'
            }
        })
        .collect();
    let trimmed = sanitized.trim_matches('-');
    if trimmed.is_empty() {
        "workspace".to_owned()
    } else {
        trimmed.chars().take(64).collect()
    }
}

fn row_object(value: &Value, label: &str) -> Result<Map<String, Value>, AppError> {
    match value {
        Value::Object(map) => Ok(map.clone()),
        _ => Err(invalid(format!("{label} must be an object"))),
    }
}

fn row_uuid(map: &Map<String, Value>, field: &str, label: &str) -> Result<Uuid, AppError> {
    let raw = map
        .get(field)
        .and_then(Value::as_str)
        .ok_or_else(|| invalid(format!("{label} {field} is required")))?;
    Uuid::parse_str(raw.trim()).map_err(|_| invalid(format!("{label} {field} is invalid")))
}

fn ensure_unique_id(ids: &mut HashSet<Uuid>, id: Uuid, label: &str) -> Result<(), AppError> {
    if ids.insert(id) {
        Ok(())
    } else {
        Err(invalid(format!("backup contains duplicate {label} id")))
    }
}

fn check_project_ref(
    map: &Map<String, Value>,
    label: &str,
    project_ids: &HashSet<Uuid>,
    required: bool,
) -> Result<(), AppError> {
    let Some(value) = map.get("project_id") else {
        return if required {
            Err(invalid(format!("{label} project_id is required")))
        } else {
            Ok(())
        };
    };
    if value.is_null() {
        return if required {
            Err(invalid(format!("{label} project_id is required")))
        } else {
            Ok(())
        };
    }
    let raw = value
        .as_str()
        .ok_or_else(|| invalid(format!("{label} project_id is invalid")))?;
    let project_id = Uuid::parse_str(raw.trim()).map_err(|_| invalid(format!("{label} project_id is invalid")))?;
    if project_id != Uuid::nil() && !project_ids.contains(&project_id) {
        return Err(invalid(format!(
            "{label} references a project that is not in the backup"
        )));
    }
    Ok(())
}
