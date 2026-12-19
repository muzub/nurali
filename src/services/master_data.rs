use std::collections::{BTreeMap, HashSet};

use laravel::db;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::auth::{AuthUser, PERM_CREATE, PERM_DELETE_OWN, PERM_EDIT, PERM_MASTER, PERM_SETTINGS};
use crate::dto::master_data::{
    CreateDatasetInput, CreateOptionListInput, DatasetDetailDto, DatasetDto, DatasetListDto, DatasetPageLinksDto,
    DatasetVersionDto, LookupQuery, LookupResultDto, MasterDataAbilitiesDto, OptionListDto, OptionListListDto,
    OptionListPublicationDto, PageLinkDto, PublishOptionListInput, UpdateDatasetInput, UpdateOptionListInput,
};
use crate::dto::pages::FieldDto;
use crate::services::workspace_settings;
use crate::support::AppError;

mod parser;
mod public_lookup;
mod validation;

pub use parser::{ParsedImport, parse_delimited, preview_import};
pub use public_lookup::{
    VerifiedLookupOtp, public_lookup, start_lookup_otp, validate_publish_lookup_bindings, verify_lookup_otp,
};
pub use validation::{ValidatedDataset, ValidatedRow, validate_dataset, validate_dataset_parts};

const MAX_OPTION_ALIASES: usize = 20;
const MAX_OPTION_PROJECTS: usize = 100;
const MAX_OPTION_ALIAS_BYTES: usize = 150;
const MAX_PARENT_BYTES: usize = 255;

#[derive(db::FromRow)]
struct DatasetRow {
    id: Uuid,
    workspace_id: Uuid,
    project_id: Uuid,
    title: String,
    description: String,
    key_column: String,
    columns: String,
    version: i32,
    archived: bool,
    row_count: i32,
    created_at: Timestamp,
    updated_at: Timestamp,
}

#[derive(db::FromRow)]
struct DatasetVersionRow {
    id: Uuid,
    dataset_id: Uuid,
    version: i32,
    key_column: String,
    columns: String,
    row_count: i32,
    created_by: Option<Uuid>,
    created_at: Timestamp,
}

#[derive(db::FromRow)]
struct DatasetDataRow {
    data: String,
}

#[derive(db::FromRow)]
struct VersionReturningRow {
    version: i32,
}

#[derive(db::FromRow)]
struct OptionListRow {
    id: Uuid,
    workspace_id: Uuid,
    project_id: Uuid,
    name: String,
    options: String,
    publication: String,
    created_at: Timestamp,
    updated_at: Timestamp,
}

struct DatasetRowInsert {
    version_id: Uuid,
    key_value: String,
    data: Value,
}

struct ValidatedOptionList {
    name: String,
    options: Vec<String>,
}

enum PublishOutcome {
    Updated(OptionListRow),
    Missing,
    Stale,
    Conflict,
}

pub async fn master_enabled(workspace_id: Uuid) -> Result<bool, AppError> {
    workspace_settings::is_feature_enabled(workspace_id, "master").await
}

pub async fn abilities(auth: &AuthUser) -> Result<MasterDataAbilitiesDto, AppError> {
    let enabled = master_enabled(auth.workspace_id).await?;
    let master = auth.has_permission(PERM_MASTER);

    Ok(MasterDataAbilitiesDto {
        create: enabled && master,
        edit: enabled && master && auth.has_permission(PERM_EDIT),
        delete: enabled && master && auth.has_permission(PERM_DELETE_OWN),
        publish: enabled && auth.has_permission(PERM_SETTINGS) && master,
    })
}

pub fn ensure_project_access(auth: &AuthUser, project_id: Uuid) -> Result<(), AppError> {
    if project_id == Uuid::nil() || auth.can_access_project(project_id) {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

pub async fn resolve_project_for_create(auth: &AuthUser, requested: Option<Uuid>) -> Result<Uuid, AppError> {
    if let Some(project_id) = requested {
        if project_id == Uuid::nil() {
            return Ok(project_id);
        }
        let workspace_id = auth.workspace_id;
        let exists: Option<Uuid> =
            db::query!("SELECT id FROM projects WHERE id = {project_id} AND workspace_id = {workspace_id}")
                .select_one_as::<Uuid>()
                .await?;
        if exists.is_none() || !auth.can_access_project(project_id) {
            return Err(AppError::Forbidden);
        }
        return Ok(project_id);
    }

    Ok(auth.assigned_project_ids.first().copied().unwrap_or(Uuid::nil()))
}

async fn require_feature(auth: &AuthUser) -> Result<(), AppError> {
    workspace_settings::require_feature(auth.workspace_id, "master").await
}

fn require_permission(auth: &AuthUser, permission: &str) -> Result<(), AppError> {
    if auth.has_permission(permission) {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

/// Master data mutations require the master-data permission plus the specific action grant.
fn require_master_permission(auth: &AuthUser, permission: &str) -> Result<(), AppError> {
    require_permission(auth, PERM_MASTER)?;
    require_permission(auth, permission)
}

fn parse_json_column<T: DeserializeOwned>(text: &str, label: &str) -> Result<T, AppError> {
    serde_json::from_str(text).map_err(|error| AppError::Internal(format!("invalid {label}: {error}")))
}

fn to_json_value<T: serde::Serialize>(value: &T) -> Result<Value, AppError> {
    serde_json::to_value(value).map_err(|error| AppError::Internal(error.to_string()))
}

fn dataset_row_to_dto(row: DatasetRow) -> Result<DatasetDto, AppError> {
    let columns: Vec<String> = parse_json_column(&row.columns, "dataset columns")?;

    Ok(DatasetDto {
        id: row.id,
        workspace_id: row.workspace_id,
        project_id: row.project_id,
        title: row.title,
        description: row.description,
        key_column: row.key_column,
        columns,
        version: row.version,
        archived: row.archived,
        row_count: row.row_count,
        created_at: row.created_at,
        updated_at: row.updated_at,
    })
}

async fn find_dataset(workspace_id: Uuid, dataset_id: Uuid, active_only: bool) -> Result<Option<DatasetDto>, AppError> {
    let record: Option<DatasetRow> = if active_only {
        db::query!(
            "SELECT id, workspace_id, project_id, title, description, key_column, columns::text AS columns, version,
                    archived, row_count, created_at, updated_at
             FROM datasets
             WHERE id = {dataset_id} AND workspace_id = {workspace_id} AND archived = false"
        )
        .select_one_as::<DatasetRow>()
        .await?
    } else {
        db::query!(
            "SELECT id, workspace_id, project_id, title, description, key_column, columns::text AS columns, version,
                    archived, row_count, created_at, updated_at
             FROM datasets
             WHERE id = {dataset_id} AND workspace_id = {workspace_id}"
        )
        .select_one_as::<DatasetRow>()
        .await?
    };

    record.map(dataset_row_to_dto).transpose()
}

async fn load_dataset_detail_internal(workspace_id: Uuid, dataset_id: Uuid) -> Result<DatasetDetailDto, AppError> {
    let dataset = find_dataset(workspace_id, dataset_id, false)
        .await?
        .ok_or(AppError::DatasetNotFound)?;
    let version_number = dataset.version;

    let version_record: Option<DatasetVersionRow> = db::query!(
        "SELECT id, dataset_id, version, key_column, columns::text AS columns, row_count, created_by, created_at
         FROM dataset_versions
         WHERE dataset_id = {dataset_id} AND version = {version_number}"
    )
    .select_one_as::<DatasetVersionRow>()
    .await?;
    let version_record = version_record.ok_or_else(|| AppError::Internal("dataset version not found".to_owned()))?;
    let version_id = version_record.id;
    let version_columns: Vec<String> = parse_json_column(&version_record.columns, "dataset version columns")?;

    let row_records = db::query!(
        "SELECT data::text AS data
         FROM dataset_rows
         WHERE version_id = {version_id}
         ORDER BY key_value ASC"
    )
    .select_as::<DatasetDataRow>()
    .await?;
    let mut rows = Vec::with_capacity(row_records.len());
    for row in row_records {
        rows.push(parse_json_column::<BTreeMap<String, String>>(&row.data, "dataset row")?);
    }

    let version = DatasetVersionDto {
        id: version_record.id,
        dataset_id: version_record.dataset_id,
        version: version_record.version,
        key_column: version_record.key_column,
        columns: version_columns,
        row_count: version_record.row_count,
        rows,
        created_by: version_record.created_by,
        created_at: version_record.created_at,
    };

    Ok(DatasetDetailDto { dataset, version })
}

fn build_row_inserts(version_id: Uuid, rows: &[ValidatedRow]) -> Result<Vec<DatasetRowInsert>, AppError> {
    rows.iter()
        .map(|row| {
            Ok(DatasetRowInsert {
                version_id,
                key_value: row.key_value.clone(),
                data: to_json_value(&row.data)?,
            })
        })
        .collect()
}

async fn insert_dataset_rows(rows: &[DatasetRowInsert]) -> laravel::Result<()> {
    const CHUNK_SIZE: usize = 2_000;

    for chunk in rows.chunks(CHUNK_SIZE) {
        db::query!(
            "INSERT INTO dataset_rows (version_id, key_value, data) VALUES {...chunk(version_id, key_value, data)}"
        )
        .insert()
        .await?;
    }

    Ok(())
}

pub async fn list_datasets(auth: &AuthUser, project_filter: Option<&str>) -> Result<DatasetListDto, AppError> {
    require_permission(auth, PERM_MASTER)?;
    require_feature(auth).await?;
    let workspace_id = auth.workspace_id;

    let specific_project = match project_filter.map(str::trim).filter(|value| !value.is_empty()) {
        None => None,
        Some(value) if value.eq_ignore_ascii_case("all") => None,
        Some(value) => {
            let project_id = Uuid::parse_str(value).map_err(|_| AppError::Forbidden)?;
            if project_id != Uuid::nil() && !auth.can_access_project(project_id) {
                return Err(AppError::Forbidden);
            }
            Some(project_id)
        }
    };

    let rows = db::query!(
        "SELECT id, workspace_id, project_id, title, description, key_column, columns::text AS columns, version, archived,
                row_count, created_at, updated_at
         FROM datasets
         WHERE workspace_id = {workspace_id} AND archived = false
         ORDER BY updated_at DESC, id ASC"
    )
    .select_as::<DatasetRow>()
    .await?;

    let mut datasets = Vec::with_capacity(rows.len());
    for row in rows {
        let dataset = dataset_row_to_dto(row)?;
        let visible = if let Some(project_id) = specific_project {
            dataset.project_id == project_id
        } else {
            auth.has_all_projects()
                || dataset.project_id == Uuid::nil()
                || auth.assigned_project_ids.contains(&dataset.project_id)
        };
        if visible {
            datasets.push(dataset);
        }
    }

    Ok(DatasetListDto { datasets })
}

pub async fn get_dataset(auth: &AuthUser, dataset_id: Uuid) -> Result<DatasetDetailDto, AppError> {
    require_permission(auth, PERM_MASTER)?;
    require_feature(auth).await?;

    let detail = load_dataset_detail_internal(auth.workspace_id, dataset_id).await?;
    ensure_project_access(auth, detail.dataset.project_id)?;

    Ok(detail)
}

pub async fn create_dataset(auth: &AuthUser, input: CreateDatasetInput) -> Result<DatasetDetailDto, AppError> {
    require_permission(auth, PERM_MASTER)?;
    require_feature(auth).await?;

    let validated = validate_dataset(&input)?;
    let project_id = resolve_project_for_create(auth, input.project_id).await?;
    let workspace_id = auth.workspace_id;
    let creator_id = auth.id;

    let ValidatedDataset {
        title,
        description,
        key_column,
        columns,
        rows,
        row_count,
    } = validated;
    let dataset_id = laravel::str::uuid7();
    let version_id = laravel::str::uuid7();
    let columns_json = to_json_value(&columns)?;
    let row_inserts = build_row_inserts(version_id, &rows)?;

    db::transaction(async |_| {
        db::query!(
            "INSERT INTO datasets
             (id, workspace_id, project_id, title, description, key_column, columns, version, archived, row_count,
              created_by, created_at, updated_at)
             VALUES ({dataset_id}, {workspace_id}, {project_id}, {title}, {description}, {key_column}, {columns_json}, 1,
                     false, {row_count}, {creator_id}, now(),
                     GREATEST(clock_timestamp(), now() + interval '1 microsecond'))"
        )
        .insert()
        .await?;
        db::query!(
            "INSERT INTO dataset_versions
             (id, dataset_id, version, key_column, columns, row_count, created_by, created_at)
             VALUES ({version_id}, {dataset_id}, 1, {key_column}, {columns_json}, {row_count}, {creator_id}, now())"
        )
        .insert()
        .await?;
        insert_dataset_rows(&row_inserts).await?;
        Ok(())
    })
    .await?;

    load_dataset_detail_internal(workspace_id, dataset_id).await
}

pub async fn update_dataset(
    auth: &AuthUser,
    dataset_id: Uuid,
    input: UpdateDatasetInput,
) -> Result<DatasetDetailDto, AppError> {
    require_master_permission(auth, PERM_EDIT)?;
    require_feature(auth).await?;
    let workspace_id = auth.workspace_id;

    let existing = find_dataset(workspace_id, dataset_id, true)
        .await?
        .ok_or(AppError::DatasetNotFound)?;
    ensure_project_access(auth, existing.project_id)?;

    let UpdateDatasetInput {
        title,
        description,
        key_column,
        columns,
        rows,
        expected_version,
    } = input;
    let description = match description {
        Some(raw) => raw.trim().to_owned(),
        None => existing.description.clone(),
    };
    let validated = validate_dataset_parts(&title, &description, &key_column, &columns, &rows)?;
    let expected_version = expected_version.unwrap_or(0);
    if expected_version > 0 && expected_version != i64::from(existing.version) {
        return Err(AppError::VersionConflict);
    }

    let ValidatedDataset {
        title,
        description,
        key_column,
        columns,
        rows,
        row_count,
    } = validated;
    let next_version_id = laravel::str::uuid7();
    let columns_json = to_json_value(&columns)?;
    let row_inserts = build_row_inserts(next_version_id, &rows)?;
    let creator_id = auth.id;

    let next_version: Option<i32> = db::transaction(async |_| {
        let updated: Option<VersionReturningRow> = db::query!(
            "UPDATE datasets
             SET title = {title}, description = {description}, key_column = {key_column}, columns = {columns_json},
                 version = version + 1, row_count = {row_count},
                 updated_at = GREATEST(clock_timestamp(), updated_at + interval '1 microsecond')
             WHERE id = {dataset_id} AND workspace_id = {workspace_id} AND archived = false
               AND ({expected_version} <= 0 OR version = {expected_version})
             RETURNING version"
        )
        .update_returning_as::<VersionReturningRow>()
        .await?;
        let Some(updated) = updated else {
            return Ok(None);
        };
        let next_version = updated.version;
        db::query!(
            "INSERT INTO dataset_versions
             (id, dataset_id, version, key_column, columns, row_count, created_by, created_at)
             VALUES ({next_version_id}, {dataset_id}, {next_version}, {key_column}, {columns_json}, {row_count},
                     {creator_id}, now())"
        )
        .insert()
        .await?;
        insert_dataset_rows(&row_inserts).await?;
        Ok(Some(next_version))
    })
    .await?;

    if next_version.is_none() {
        return Err(AppError::VersionConflict);
    }

    load_dataset_detail_internal(workspace_id, dataset_id).await
}

pub async fn archive_dataset(auth: &AuthUser, dataset_id: Uuid) -> Result<(), AppError> {
    require_master_permission(auth, PERM_DELETE_OWN)?;
    require_feature(auth).await?;
    let workspace_id = auth.workspace_id;

    let dataset = find_dataset(workspace_id, dataset_id, true)
        .await?
        .ok_or(AppError::DatasetNotFound)?;
    ensure_project_access(auth, dataset.project_id)?;
    if dataset_used_by_published_page(workspace_id, dataset_id).await? {
        return Err(AppError::DatasetInUse);
    }
    let purge_after = crate::services::recycle_bin::policy_purge_after(workspace_id).await?;
    let deleted_by = auth.id;

    db::query!(
        "UPDATE datasets
         SET archived = true,
             deleted_at = now(),
             deleted_by = {deleted_by},
             purge_after = {purge_after},
             updated_at = GREATEST(clock_timestamp(), updated_at + interval '1 microsecond')
         WHERE id = {dataset_id} AND workspace_id = {workspace_id} AND archived = false"
    )
    .update()
    .await?;

    Ok(())
}

#[derive(db::FromRow)]
struct PageLinkAssetRow {
    id: Uuid,
    project_id: Option<Uuid>,
    title: String,
}

#[derive(db::FromRow)]
struct PageFieldsRow {
    fields: String,
}

#[derive(db::FromRow)]
struct PageSnapshotFieldsRow {
    fields_snapshot: String,
}

fn field_master_ids(fields_json: &str) -> Result<Vec<Uuid>, AppError> {
    let fields: Vec<FieldDto> = parse_json_column(fields_json, "page fields")?;
    let mut ids = Vec::new();
    for field in fields {
        if let Some(master_id) = field.master_id
            && master_id != Uuid::nil()
            && !ids.contains(&master_id)
        {
            ids.push(master_id);
        }
    }
    Ok(ids)
}

async fn dataset_used_by_published_page(workspace_id: Uuid, dataset_id: Uuid) -> Result<bool, AppError> {
    let rows: Vec<PageSnapshotFieldsRow> = db::query!(
        "SELECT v.fields_snapshot::text AS fields_snapshot
         FROM asset_published_versions v
         JOIN assets a ON a.id = v.asset_id
         WHERE a.workspace_id = {workspace_id}
           AND a.type = 'page'
           AND a.deleted_at IS NULL
           AND a.status = 'Published'
           AND v.status = 'active'"
    )
    .select_as::<PageSnapshotFieldsRow>()
    .await?;

    for row in rows {
        let fields: Vec<FieldDto> = parse_json_column(&row.fields_snapshot, "published page fields")?;
        if fields.iter().any(|field| field.master_id == Some(dataset_id)) {
            return Ok(true);
        }
    }
    Ok(false)
}

pub async fn list_dataset_page_links(auth: &AuthUser) -> Result<DatasetPageLinksDto, AppError> {
    require_permission(auth, PERM_MASTER)?;
    require_feature(auth).await?;
    let workspace_id = auth.workspace_id;

    let rows: Vec<PageLinkAssetRow> = db::query!(
        "SELECT id, project_id, title
         FROM assets
         WHERE workspace_id = {workspace_id} AND type = 'page' AND deleted_at IS NULL
         ORDER BY title ASC, id ASC"
    )
    .select_as::<PageLinkAssetRow>()
    .await?;

    let mut links: BTreeMap<String, Vec<PageLinkDto>> = BTreeMap::new();
    for asset in rows {
        if !auth.has_all_projects()
            && !asset
                .project_id
                .is_some_and(|project_id| auth.assigned_project_ids.contains(&project_id))
        {
            continue;
        }

        let asset_id = asset.id;
        let draft: Option<PageFieldsRow> =
            db::query!("SELECT fields::text AS fields FROM asset_drafts WHERE asset_id = {asset_id} LIMIT 1")
                .select_one_as::<PageFieldsRow>()
                .await?;
        let mut dataset_ids = Vec::new();
        if let Some(draft) = draft {
            for dataset_id in field_master_ids(&draft.fields)? {
                if !dataset_ids.contains(&dataset_id) {
                    dataset_ids.push(dataset_id);
                }
            }
        }
        let snapshot: Option<PageSnapshotFieldsRow> = db::query!(
            "SELECT fields_snapshot::text AS fields_snapshot
             FROM asset_published_versions
             WHERE asset_id = {asset_id} AND status = 'active'
             ORDER BY version DESC
             LIMIT 1"
        )
        .select_one_as::<PageSnapshotFieldsRow>()
        .await?;
        if let Some(snapshot) = snapshot {
            for dataset_id in field_master_ids(&snapshot.fields_snapshot)? {
                if !dataset_ids.contains(&dataset_id) {
                    dataset_ids.push(dataset_id);
                }
            }
        }

        for dataset_id in dataset_ids {
            let entry = links.entry(dataset_id.to_string()).or_default();
            if !entry.iter().any(|existing| existing.id == asset.id.to_string()) {
                entry.push(PageLinkDto {
                    id: asset.id.to_string(),
                    title: asset.title.clone(),
                });
            }
        }
    }

    Ok(DatasetPageLinksDto { links })
}

fn option_list_row_to_dto(row: OptionListRow) -> Result<OptionListDto, AppError> {
    let options: Vec<String> = parse_json_column(&row.options, "option list options")?;
    let publication: OptionListPublicationDto = parse_json_column(&row.publication, "option list publication")?;

    Ok(OptionListDto {
        id: row.id,
        workspace_id: row.workspace_id,
        project_id: row.project_id,
        name: row.name,
        options,
        created_at: row.created_at,
        updated_at: row.updated_at,
        publication,
    })
}

async fn find_option_list(workspace_id: Uuid, option_list_id: Uuid) -> Result<Option<OptionListDto>, AppError> {
    let row: Option<OptionListRow> = db::query!(
        "SELECT id, workspace_id, project_id, name, options::text AS options, publication::text AS publication,
                created_at, updated_at
         FROM option_lists
         WHERE id = {option_list_id} AND workspace_id = {workspace_id}"
    )
    .select_one_as::<OptionListRow>()
    .await?;

    row.map(option_list_row_to_dto).transpose()
}

async fn load_workspace_option_lists(workspace_id: Uuid) -> Result<Vec<OptionListDto>, AppError> {
    let rows = db::query!(
        "SELECT id, workspace_id, project_id, name, options::text AS options, publication::text AS publication,
                created_at, updated_at
         FROM option_lists
         WHERE workspace_id = {workspace_id}"
    )
    .select_as::<OptionListRow>()
    .await?;

    rows.into_iter().map(option_list_row_to_dto).collect()
}

fn normalized_label(raw: &str) -> String {
    raw.trim().to_lowercase()
}

fn label_set(name: &str, aliases: &[String]) -> HashSet<String> {
    let mut labels = HashSet::new();
    let name = normalized_label(name);
    if !name.is_empty() {
        labels.insert(name);
    }
    for alias in aliases {
        let alias = normalized_label(alias);
        if !alias.is_empty() {
            labels.insert(alias);
        }
    }
    labels
}

fn official_conflict(lists: &[OptionListDto], current_id: Option<Uuid>, name: &str, aliases: &[String]) -> bool {
    let own = label_set(name, aliases);
    for list in lists {
        if !list.publication.official || Some(list.id) == current_id {
            continue;
        }
        let other = label_set(&list.name, &list.publication.aliases);
        if own.iter().any(|label| other.contains(label)) {
            return true;
        }
    }
    false
}

fn validate_option_list(name: &str, options: &[String]) -> Result<ValidatedOptionList, AppError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(AppError::ValidationFailed {
            field: "name".to_owned(),
            message: "name is required".to_owned(),
        });
    }

    let options: Vec<String> = options
        .iter()
        .map(|option| option.trim())
        .filter(|option| !option.is_empty())
        .map(str::to_owned)
        .collect();
    if options.is_empty() {
        return Err(AppError::ValidationFailed {
            field: "options".to_owned(),
            message: "at least one option is required".to_owned(),
        });
    }

    Ok(ValidatedOptionList {
        name: name.to_owned(),
        options,
    })
}

pub async fn list_option_lists(auth: &AuthUser, project_filter: Option<&str>) -> Result<OptionListListDto, AppError> {
    if !(auth.has_permission(PERM_MASTER) || auth.has_permission(PERM_CREATE) || auth.has_permission(PERM_EDIT)) {
        return Err(AppError::Forbidden);
    }
    require_feature(auth).await?;

    let specific_project = match project_filter.map(str::trim).filter(|value| !value.is_empty()) {
        None => None,
        Some(value) if value.eq_ignore_ascii_case("all") => None,
        Some(value) => {
            let project_id = Uuid::parse_str(value).map_err(|_| AppError::Forbidden)?;
            if project_id != Uuid::nil() && !auth.can_access_project(project_id) {
                return Err(AppError::Forbidden);
            }
            Some(project_id)
        }
    };

    let rows = load_workspace_option_lists(auth.workspace_id).await?;
    let mut option_lists = Vec::with_capacity(rows.len());
    for mut list in rows {
        if !auth.has_all_projects() {
            let source_accessible = list.project_id == Uuid::nil() || auth.can_access_project(list.project_id);
            if !source_accessible {
                if !list.publication.official {
                    continue;
                }
                let accessible = &auth.assigned_project_ids;
                let has_grant = list
                    .publication
                    .projects
                    .iter()
                    .any(|project_id| accessible.contains(project_id));
                if !has_grant {
                    continue;
                }
                list.publication
                    .projects
                    .retain(|project_id| accessible.contains(project_id));
            }
        }

        if let Some(project_id) = specific_project {
            let matches = list.project_id == project_id
                || (list.publication.official && list.publication.projects.contains(&project_id));
            if !matches {
                continue;
            }
        }

        option_lists.push(list);
    }

    option_lists.sort_by(|left, right| {
        left.name
            .to_lowercase()
            .cmp(&right.name.to_lowercase())
            .then_with(|| left.id.to_string().cmp(&right.id.to_string()))
    });

    Ok(OptionListListDto { option_lists })
}

pub async fn create_option_list(auth: &AuthUser, input: CreateOptionListInput) -> Result<OptionListDto, AppError> {
    require_permission(auth, PERM_MASTER)?;
    require_feature(auth).await?;

    let project_id = resolve_project_for_create(auth, input.project_id).await?;
    let ValidatedOptionList { name, options } = validate_option_list(&input.name, &input.options)?;
    let workspace_id = auth.workspace_id;

    let workspace_lists = load_workspace_option_lists(workspace_id).await?;
    if official_conflict(&workspace_lists, None, &name, &[]) {
        return Err(AppError::OfficialListExists);
    }

    let option_list_id = laravel::str::uuid7();
    let options_json = to_json_value(&options)?;
    db::query!(
        "INSERT INTO option_lists (id, workspace_id, project_id, name, options, created_at, updated_at)
         VALUES ({option_list_id}, {workspace_id}, {project_id}, {name}, {options_json}, now(),
                 GREATEST(clock_timestamp(), now() + interval '1 microsecond'))"
    )
    .insert()
    .await?;

    find_option_list(workspace_id, option_list_id)
        .await?
        .ok_or_else(|| AppError::Internal("option list not found after insert".to_owned()))
}

pub async fn update_option_list(
    auth: &AuthUser,
    option_list_id: Uuid,
    input: UpdateOptionListInput,
) -> Result<OptionListDto, AppError> {
    require_master_permission(auth, PERM_EDIT)?;
    require_feature(auth).await?;
    let workspace_id = auth.workspace_id;

    let current = find_option_list(workspace_id, option_list_id)
        .await?
        .ok_or(AppError::OptionListNotFound)?;
    ensure_project_access(auth, current.project_id)?;

    let expected_raw = input
        .expected_updated_at
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or(AppError::InvalidVersion)?;
    let expected_updated_at: Timestamp = expected_raw.parse().map_err(|_| AppError::InvalidVersion)?;
    if current.updated_at != expected_updated_at {
        return Err(AppError::VersionConflict);
    }

    let ValidatedOptionList { name, options } = validate_option_list(&input.name, &input.options)?;
    if current.publication.official {
        let workspace_lists = load_workspace_option_lists(workspace_id).await?;
        if official_conflict(
            &workspace_lists,
            Some(option_list_id),
            &name,
            &current.publication.aliases,
        ) {
            return Err(AppError::OfficialOptionListExists);
        }
    }

    let options_json = to_json_value(&options)?;
    let updated: Option<OptionListRow> = db::query!(
        "UPDATE option_lists
         SET name = {name}, options = {options_json},
             updated_at = GREATEST(clock_timestamp(), updated_at + interval '1 microsecond')
         WHERE id = {option_list_id} AND workspace_id = {workspace_id} AND updated_at = {expected_updated_at}
         RETURNING id, workspace_id, project_id, name, options::text AS options, publication::text AS publication,
                   created_at, updated_at"
    )
    .update_returning_as::<OptionListRow>()
    .await?;
    let Some(updated) = updated else {
        return Err(AppError::VersionConflict);
    };

    option_list_row_to_dto(updated)
}

pub async fn publish_option_list(
    auth: &AuthUser,
    option_list_id: Uuid,
    input: PublishOptionListInput,
) -> Result<OptionListDto, AppError> {
    if !auth.has_permission(PERM_SETTINGS) || !auth.has_permission(PERM_MASTER) {
        return Err(AppError::Forbidden);
    }
    require_feature(auth).await?;
    let workspace_id = auth.workspace_id;

    let current = find_option_list(workspace_id, option_list_id)
        .await?
        .ok_or(AppError::OptionListNotFound)?;
    ensure_project_access(auth, current.project_id)?;

    let expected_raw = input
        .expected_updated_at
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or(AppError::InvalidBody)?;
    let expected_updated_at: Timestamp = expected_raw.parse().map_err(|_| AppError::InvalidBody)?;

    if input.aliases.len() > MAX_OPTION_ALIASES || input.projects.len() > MAX_OPTION_PROJECTS {
        return Err(AppError::InvalidPublication);
    }

    let publication = if !input.official {
        OptionListPublicationDto::default()
    } else {
        let mut aliases = Vec::new();
        let mut seen_aliases = HashSet::new();
        for raw_alias in &input.aliases {
            let alias = raw_alias.trim();
            if alias.is_empty() {
                continue;
            }
            if alias.len() > MAX_OPTION_ALIAS_BYTES {
                return Err(AppError::InvalidPublication);
            }
            if !seen_aliases.insert(alias.to_lowercase()) {
                return Err(AppError::InvalidPublication);
            }
            aliases.push(alias.to_owned());
        }

        let mut projects = Vec::new();
        let mut seen_projects = HashSet::new();
        for project_id in &input.projects {
            if *project_id == Uuid::nil() {
                return Err(AppError::InvalidPublication);
            }
            if !seen_projects.insert(*project_id) {
                continue;
            }
            let exists: Option<Uuid> = db::query!(
                "SELECT id FROM projects
                 WHERE id = {project_id} AND workspace_id = {workspace_id} AND is_archived = false"
            )
            .select_one_as::<Uuid>()
            .await?;
            if exists.is_none() {
                return Err(AppError::InvalidPublication);
            }
            projects.push(*project_id);
        }

        if input.parents.len() > current.options.len() {
            return Err(AppError::InvalidPublication);
        }
        let mut parents = BTreeMap::new();
        for (key, raw_value) in &input.parents {
            if !current.options.iter().any(|option| option == key) {
                return Err(AppError::InvalidPublication);
            }
            let value = raw_value.trim();
            if value.is_empty() || value.len() > MAX_PARENT_BYTES {
                return Err(AppError::InvalidPublication);
            }
            parents.insert(key.clone(), value.to_owned());
        }

        OptionListPublicationDto {
            official: true,
            aliases,
            projects,
            parents,
        }
    };

    let publication_json = to_json_value(&publication)?;

    let outcome = db::transaction(async |_| {
        let _workspace_lock: Option<Uuid> =
            db::query!("SELECT id FROM workspaces WHERE id = {workspace_id} FOR UPDATE")
                .select_one_as::<Uuid>()
                .await?;
        let locked: Option<OptionListRow> = db::query!(
            "SELECT id, workspace_id, project_id, name, options::text AS options, publication::text AS publication,
                    created_at, updated_at
             FROM option_lists
             WHERE id = {option_list_id} AND workspace_id = {workspace_id}
             FOR UPDATE"
        )
        .select_one_as::<OptionListRow>()
        .await?;
        let Some(locked) = locked else {
            return Ok(PublishOutcome::Missing);
        };
        if locked.updated_at != expected_updated_at {
            return Ok(PublishOutcome::Stale);
        }

        if publication.official {
            let others: Vec<OptionListRow> = db::query!(
                "SELECT id, workspace_id, project_id, name, options::text AS options, publication::text AS publication,
                        created_at, updated_at
                 FROM option_lists
                 WHERE workspace_id = {workspace_id} AND id <> {option_list_id}"
            )
            .select_as::<OptionListRow>()
            .await?;
            let own_labels = label_set(&locked.name, &publication.aliases);
            for other in others {
                let other_publication: OptionListPublicationDto = serde_json::from_str(&other.publication)?;
                if !other_publication.official {
                    continue;
                }
                let other_labels = label_set(&other.name, &other_publication.aliases);
                if own_labels.iter().any(|label| other_labels.contains(label)) {
                    return Ok(PublishOutcome::Conflict);
                }
            }
        }

        let updated: Option<OptionListRow> = db::query!(
            "UPDATE option_lists
             SET publication = {publication_json},
                 updated_at = GREATEST(clock_timestamp(), updated_at + interval '1 microsecond')
             WHERE id = {option_list_id} AND workspace_id = {workspace_id}
             RETURNING id, workspace_id, project_id, name, options::text AS options, publication::text AS publication,
                       created_at, updated_at"
        )
        .update_returning_as::<OptionListRow>()
        .await?;

        Ok(match updated {
            Some(row) => PublishOutcome::Updated(row),
            None => PublishOutcome::Missing,
        })
    })
    .await?;

    match outcome {
        PublishOutcome::Updated(row) => option_list_row_to_dto(row),
        PublishOutcome::Missing => Err(AppError::OptionListNotFound),
        PublishOutcome::Stale | PublishOutcome::Conflict => Err(AppError::PublicationConflict),
    }
}

pub async fn delete_option_list(auth: &AuthUser, option_list_id: Uuid) -> Result<(), AppError> {
    require_master_permission(auth, PERM_DELETE_OWN)?;
    require_feature(auth).await?;
    let workspace_id = auth.workspace_id;

    let current = find_option_list(workspace_id, option_list_id)
        .await?
        .ok_or(AppError::OptionListNotFound)?;
    ensure_project_access(auth, current.project_id)?;

    db::query!("DELETE FROM option_lists WHERE id = {option_list_id} AND workspace_id = {workspace_id}")
        .delete()
        .await?;

    Ok(())
}

pub async fn lookup_key(auth: &AuthUser, dataset_id: Uuid, query: LookupQuery) -> Result<LookupResultDto, AppError> {
    if !auth.has_permission(PERM_MASTER) {
        return Err(AppError::Forbidden);
    }
    let workspace_id = auth.workspace_id;
    let enabled = workspace_settings::is_feature_enabled(workspace_id, "master")
        .await
        .map_err(|_| AppError::LookupFailed)?;
    if !enabled {
        return Err(AppError::Forbidden);
    }

    let project_id: Option<Uuid> = db::query!(
        "SELECT project_id FROM datasets
             WHERE id = {dataset_id} AND workspace_id = {workspace_id}
               AND archived = false AND deleted_at IS NULL"
    )
    .select_one_as::<Uuid>()
    .await
    .map_err(|_| AppError::LookupFailed)?;
    let Some(project_id) = project_id else {
        return Err(AppError::DatasetNotFound);
    };
    ensure_project_access(auth, project_id)?;

    let version_value = query.version.filter(|value| *value > 0).unwrap_or(1);
    let version = i32::try_from(version_value).unwrap_or(i32::MAX);
    let key_raw = query.key.unwrap_or_default();
    if key_raw.trim().is_empty() {
        return Ok(LookupResultDto {
            found: false,
            key: key_raw,
            dataset_id,
            version,
            data: None,
            field_values: None,
        });
    }

    let version_id: Option<Uuid> =
        db::query!("SELECT id FROM dataset_versions WHERE dataset_id = {dataset_id} AND version = {version}")
            .select_one_as::<Uuid>()
            .await
            .map_err(|_| AppError::LookupFailed)?;
    let Some(version_id) = version_id else {
        return Ok(LookupResultDto {
            found: false,
            key: key_raw,
            dataset_id,
            version,
            data: None,
            field_values: None,
        });
    };

    let data_text: Option<String> = db::query!(
        "SELECT data::text AS data
         FROM dataset_rows
         WHERE version_id = {version_id}
           AND lower(btrim(key_value)) = lower(btrim({key_raw}::text))
         LIMIT 1"
    )
    .select_one_as::<String>()
    .await
    .map_err(|_| AppError::LookupFailed)?;

    let data = match data_text {
        Some(text) => {
            Some(serde_json::from_str::<BTreeMap<String, String>>(&text).map_err(|_| AppError::LookupFailed)?)
        }
        None => None,
    };

    Ok(LookupResultDto {
        found: data.is_some(),
        key: key_raw,
        dataset_id,
        version,
        data,
        field_values: None,
    })
}
