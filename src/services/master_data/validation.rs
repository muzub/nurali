use std::collections::{BTreeMap, HashSet};

use crate::dto::master_data::CreateDatasetInput;
use crate::support::AppError;

const MAX_DATASET_BYTES: usize = 5 * 1024 * 1024;
const MAX_COLUMNS: usize = 100;
const MAX_ROWS: usize = 10_000;
const MAX_COLUMN_NAME_BYTES: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedRow {
    pub key_value: String,
    pub data: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedDataset {
    pub title: String,
    pub description: String,
    pub key_column: String,
    pub columns: Vec<String>,
    pub rows: Vec<ValidatedRow>,
    pub row_count: i32,
}

pub fn validate_dataset(input: &CreateDatasetInput) -> Result<ValidatedDataset, AppError> {
    validate_dataset_parts(
        &input.title,
        &input.description,
        &input.key_column,
        &input.columns,
        &input.rows,
    )
}

pub fn validate_dataset_parts(
    title: &str,
    description: &str,
    key_column: &str,
    columns: &[String],
    rows: &[BTreeMap<String, String>],
) -> Result<ValidatedDataset, AppError> {
    let title = title.trim();
    if title.is_empty() {
        return Err(AppError::ValidationFailed {
            field: "title".to_owned(),
            message: "title is required".to_owned(),
        });
    }
    let description = description.trim().to_owned();

    if columns.is_empty() {
        return Err(AppError::ValidationFailed {
            field: "columns".to_owned(),
            message: "at least one column is required".to_owned(),
        });
    }
    if columns.len() > MAX_COLUMNS {
        return Err(AppError::ValidationFailed {
            field: "columns".to_owned(),
            message: "dataset may not have more than 100 columns".to_owned(),
        });
    }

    let mut normalized_columns = Vec::with_capacity(columns.len());
    for raw_column in columns {
        let column = raw_column.trim();
        if column.is_empty() {
            return Err(AppError::ValidationFailed {
                field: "columns".to_owned(),
                message: "column names must not be blank".to_owned(),
            });
        }
        if column.len() > MAX_COLUMN_NAME_BYTES {
            return Err(AppError::ValidationFailed {
                field: "columns".to_owned(),
                message: "column name may not be greater than 200 bytes".to_owned(),
            });
        }
        normalized_columns.push(column.to_owned());
    }

    let mut seen_columns: HashSet<&str> = HashSet::new();
    for column in &normalized_columns {
        if !seen_columns.insert(column.as_str()) {
            return Err(AppError::ValidationFailed {
                field: "columns".to_owned(),
                message: format!("duplicate column: {column}"),
            });
        }
    }

    let key_column = key_column.trim();
    if !normalized_columns.iter().any(|column| column == key_column) {
        return Err(AppError::ValidationFailed {
            field: "key_column".to_owned(),
            message: "key column must match a column".to_owned(),
        });
    }

    if rows.is_empty() {
        return Err(AppError::ValidationFailed {
            field: "rows".to_owned(),
            message: "at least one row is required".to_owned(),
        });
    }
    if rows.len() > MAX_ROWS {
        return Err(AppError::ValidationFailed {
            field: "rows".to_owned(),
            message: "dataset may not have more than 10000 rows".to_owned(),
        });
    }

    let mut total_bytes = title.len() + key_column.len() + normalized_columns.iter().map(String::len).sum::<usize>();
    let mut validated_rows = Vec::with_capacity(rows.len());
    for raw_row in rows {
        let mut data = BTreeMap::new();
        for column in &normalized_columns {
            let value = raw_row.get(column).cloned().unwrap_or_default();
            total_bytes += column.len() + value.len();
            data.insert(column.clone(), value);
        }
        let key_value = data.get(key_column).map_or("", String::as_str).trim().to_owned();
        validated_rows.push(ValidatedRow { key_value, data });
    }

    if validated_rows.iter().any(|row| row.key_value.is_empty()) {
        return Err(AppError::ValidationFailed {
            field: "rows".to_owned(),
            message: "key values must not be blank".to_owned(),
        });
    }

    let mut seen_keys: HashSet<&str> = HashSet::new();
    for row in &validated_rows {
        if !seen_keys.insert(row.key_value.as_str()) {
            return Err(AppError::ValidationFailed {
                field: "rows".to_owned(),
                message: format!("duplicate key: {}", row.key_value),
            });
        }
    }

    if total_bytes > MAX_DATASET_BYTES {
        return Err(AppError::ValidationFailed {
            field: "rows".to_owned(),
            message: "dataset is too large".to_owned(),
        });
    }

    let row_count = i32::try_from(validated_rows.len()).unwrap_or(i32::MAX);

    Ok(ValidatedDataset {
        title: title.to_owned(),
        description,
        key_column: key_column.to_owned(),
        columns: normalized_columns,
        rows: validated_rows,
        row_count,
    })
}
