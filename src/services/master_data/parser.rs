use std::collections::{BTreeMap, HashSet};

use crate::dto::master_data::{DuplicateEntryDto, ImportPreviewDto};
use crate::support::AppError;

const MAX_IMPORT_BYTES: usize = 5 * 1024 * 1024;
const MAX_COLUMNS: usize = 100;
const MAX_RECORDS: usize = 10_001;
const MAX_COLUMN_NAME_BYTES: usize = 200;

const HEADER_WORDS: &[&str] = &[
    "id",
    "name",
    "department",
    "division",
    "supervisor",
    "batch",
    "email",
    "phone",
    "code",
    "option",
    "title",
    "faculty",
    "size",
    "key",
    "nip",
    "nim",
    "role",
    "status",
];

const RESERVED_COLUMN_NAMES: &[&str] = &["__proto__", "constructor", "prototype"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedImport {
    pub columns: Vec<String>,
    pub rows: Vec<BTreeMap<String, String>>,
    pub has_header: bool,
    pub delimiter: String,
    pub detected_key: String,
    pub duplicates: Vec<DuplicateEntryDto>,
    pub blank_keys: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CellState {
    Start,
    Unquoted,
    Quoted,
    AfterQuote,
}

pub fn parse_delimited(raw: &str) -> Result<ParsedImport, AppError> {
    if raw.len() > MAX_IMPORT_BYTES {
        return Err(AppError::ParseFailed("import is too large".to_owned()));
    }

    let text = raw.strip_prefix('\u{feff}').unwrap_or(raw);
    let text = text.trim_start_matches(['\r', '\n']);
    let delimiter = detect_delimiter(text);
    let chars: Vec<char> = text.chars().collect();

    let mut records: Vec<Vec<String>> = Vec::new();
    let mut cells: Vec<String> = Vec::new();
    let mut cell = String::new();
    let mut state = CellState::Start;
    let mut index = 0;

    while index < chars.len() {
        let character = chars[index];

        match state {
            CellState::Start => {
                if character == '"' {
                    state = CellState::Quoted;
                    index += 1;
                } else if character == delimiter {
                    finish_cell(&mut cells, &mut cell);
                    index += 1;
                } else if character == '\r' || character == '\n' {
                    finish_row(&mut records, &mut cells, &mut cell)?;
                    index = skip_newline(&chars, index, character);
                } else {
                    cell.push(character);
                    state = CellState::Unquoted;
                    index += 1;
                }
            }
            CellState::Unquoted => {
                if character == '"' {
                    return Err(AppError::ParseFailed("malformed quote".to_owned()));
                }
                if character == delimiter {
                    finish_cell(&mut cells, &mut cell);
                    state = CellState::Start;
                    index += 1;
                } else if character == '\r' || character == '\n' {
                    finish_row(&mut records, &mut cells, &mut cell)?;
                    state = CellState::Start;
                    index = skip_newline(&chars, index, character);
                } else {
                    cell.push(character);
                    index += 1;
                }
            }
            CellState::Quoted => {
                if character == '"' {
                    if index + 1 < chars.len() && chars[index + 1] == '"' {
                        cell.push('"');
                        index += 2;
                    } else {
                        state = CellState::AfterQuote;
                        index += 1;
                    }
                } else {
                    cell.push(character);
                    index += 1;
                }
            }
            CellState::AfterQuote => {
                if character == delimiter {
                    finish_cell(&mut cells, &mut cell);
                    state = CellState::Start;
                    index += 1;
                } else if character == ' ' || character == '\t' {
                    index += 1;
                } else if character == '\r' || character == '\n' {
                    finish_row(&mut records, &mut cells, &mut cell)?;
                    state = CellState::Start;
                    index = skip_newline(&chars, index, character);
                } else {
                    return Err(AppError::ParseFailed("malformed quote".to_owned()));
                }
            }
        }
    }

    if state == CellState::Quoted {
        return Err(AppError::ParseFailed("unclosed quote".to_owned()));
    }
    finish_row(&mut records, &mut cells, &mut cell)?;

    if records.is_empty() {
        return Ok(ParsedImport {
            columns: Vec::new(),
            rows: Vec::new(),
            has_header: false,
            delimiter: delimiter.to_string(),
            detected_key: String::new(),
            duplicates: Vec::new(),
            blank_keys: 0,
        });
    }

    let first_row = &records[0];
    let has_header = first_row.iter().any(|cell| cell_has_header_word(cell))
        && !first_row.iter().any(|cell| cell_looks_like_data(cell));
    let width = records.iter().map(Vec::len).max().unwrap_or(0);
    let header_row = has_header.then_some(first_row);

    let mut used_names: HashSet<String> = HashSet::new();
    let mut columns: Vec<String> = Vec::with_capacity(width);
    for position in 1..=width {
        let fallback = format!("Column {position}");
        let raw_name = header_row
            .and_then(|header| header.get(position - 1))
            .filter(|name| !name.is_empty())
            .cloned()
            .unwrap_or(fallback);
        let base = truncate_utf8_bytes(&raw_name, MAX_COLUMN_NAME_BYTES);
        let folded = base.to_lowercase();
        if RESERVED_COLUMN_NAMES.contains(&folded.as_str()) {
            return Err(AppError::ParseFailed("reserved column name".to_owned()));
        }

        let mut candidate = base.clone();
        let mut candidate_folded = folded;
        let mut suffix = 2_usize;
        while used_names.contains(&candidate_folded) {
            candidate = format!("{base} {suffix}");
            candidate_folded = candidate.to_lowercase();
            suffix += 1;
        }
        used_names.insert(candidate_folded);
        columns.push(candidate);
    }

    let data_records = if has_header { &records[1..] } else { &records[..] };
    let mut rows: Vec<BTreeMap<String, String>> = Vec::with_capacity(data_records.len());
    for record in data_records {
        let mut row = BTreeMap::new();
        for (position, column) in columns.iter().enumerate() {
            let value = record.get(position).cloned().unwrap_or_default();
            row.insert(column.clone(), value);
        }
        rows.push(row);
    }

    let detected_key = columns
        .iter()
        .find_map(|column| {
            let lower = column.trim().to_lowercase();
            (lower.contains("id") || matches!(lower.as_str(), "key" | "code" | "nip" | "nim")).then(|| column.clone())
        })
        .or_else(|| columns.first().cloned())
        .unwrap_or_default();

    let mut blank_keys = 0_i64;
    let mut counts: Vec<(String, i64)> = Vec::new();
    if !detected_key.is_empty() {
        for row in &rows {
            let value = row.get(&detected_key).map_or("", String::as_str).trim();
            if value.is_empty() {
                blank_keys += 1;
                continue;
            }
            if let Some(entry) = counts.iter_mut().find(|(key, _)| key == value) {
                entry.1 += 1;
            } else {
                counts.push((value.to_owned(), 1));
            }
        }
    }
    let duplicates = counts
        .into_iter()
        .filter(|(_, count)| *count > 1)
        .map(|(key, count)| DuplicateEntryDto { key, count })
        .collect();

    Ok(ParsedImport {
        columns,
        rows,
        has_header,
        delimiter: delimiter.to_string(),
        detected_key,
        duplicates,
        blank_keys,
    })
}

pub fn preview_import(raw_text: &str) -> Result<ImportPreviewDto, AppError> {
    let parsed = parse_delimited(raw_text)?;
    let total_rows = parsed.rows.len() as i64;
    let sample_rows = parsed.rows.iter().take(20).cloned().collect();

    Ok(ImportPreviewDto {
        columns: parsed.columns,
        sample_rows,
        total_rows,
        detected_key: parsed.detected_key,
        duplicates: parsed.duplicates,
        blank_keys: parsed.blank_keys,
        has_header: parsed.has_header,
        delimiter: parsed.delimiter,
    })
}

fn detect_delimiter(text: &str) -> char {
    let chars: Vec<char> = text.chars().collect();
    let mut tabs = 0_usize;
    let mut commas = 0_usize;
    let mut semicolons = 0_usize;
    let mut in_quotes = false;
    let mut index = 0;

    while index < chars.len() {
        let character = chars[index];
        if in_quotes {
            if character == '"' {
                if index + 1 < chars.len() && chars[index + 1] == '"' {
                    index += 2;
                    continue;
                }
                in_quotes = false;
            }
            index += 1;
            continue;
        }

        match character {
            '"' => in_quotes = true,
            '\t' => tabs += 1,
            ',' => commas += 1,
            ';' => semicolons += 1,
            '\r' | '\n' => break,
            _ => {}
        }
        index += 1;
    }

    if tabs > 0 && tabs >= commas && tabs >= semicolons {
        '\t'
    } else if commas > 0 && commas >= semicolons {
        ','
    } else if semicolons > 0 {
        ';'
    } else {
        ','
    }
}

fn skip_newline(chars: &[char], index: usize, character: char) -> usize {
    if character == '\r' && index + 1 < chars.len() && chars[index + 1] == '\n' {
        index + 2
    } else {
        index + 1
    }
}

fn finish_cell(cells: &mut Vec<String>, cell: &mut String) {
    let trimmed = cell.trim();
    cells.push(trimmed.to_owned());
    cell.clear();
}

fn finish_row(records: &mut Vec<Vec<String>>, cells: &mut Vec<String>, cell: &mut String) -> Result<(), AppError> {
    finish_cell(cells, cell);
    let row = std::mem::take(cells);
    if row.iter().all(|value| value.is_empty()) {
        return Ok(());
    }
    if row.len() > MAX_COLUMNS {
        return Err(AppError::ParseFailed("too many columns".to_owned()));
    }
    records.push(row);
    if records.len() > MAX_RECORDS {
        return Err(AppError::ParseFailed("too many rows".to_owned()));
    }
    Ok(())
}

fn cell_has_header_word(cell: &str) -> bool {
    let lower = cell.to_lowercase();
    lower
        .split(|character: char| !character.is_alphanumeric())
        .any(|token| !token.is_empty() && HEADER_WORDS.contains(&token))
}

fn cell_looks_like_data(cell: &str) -> bool {
    let bytes = cell.as_bytes();
    if bytes.len() >= 4 && bytes[..4].eq_ignore_ascii_case(b"EMP-") {
        return true;
    }
    if bytes.first() == Some(&b'0') {
        let digits = bytes[1..].iter().take_while(|byte| byte.is_ascii_digit()).count();
        if digits >= 3 {
            return true;
        }
    }
    let uppercase = bytes.iter().take_while(|byte| byte.is_ascii_uppercase()).count();
    uppercase >= 2
        && bytes.get(uppercase) == Some(&b'-')
        && bytes.get(uppercase + 1).is_some_and(|byte| byte.is_ascii_digit())
}

fn truncate_utf8_bytes(value: &str, max_bytes: usize) -> String {
    if value.len() <= max_bytes {
        return value.to_owned();
    }
    let mut end = max_bytes;
    while !value.is_char_boundary(end) {
        end -= 1;
    }
    value[..end].to_owned()
}
