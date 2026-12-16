use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct MarginsMm {
    #[serde(default)]
    pub top: f64,
    #[serde(default)]
    pub right: f64,
    #[serde(default)]
    pub bottom: f64,
    #[serde(default)]
    pub left: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LetterheadDto {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preset: Option<String>,
    #[serde(default, alias = "bannerWidthMm", skip_serializing_if = "Option::is_none")]
    pub banner_width_mm: Option<f64>,
    #[serde(default, alias = "bannerHeightMm", skip_serializing_if = "Option::is_none")]
    pub banner_height_mm: Option<f64>,
    #[serde(default, alias = "bannerTopMm", skip_serializing_if = "Option::is_none")]
    pub banner_top_mm: Option<f64>,
    #[serde(default, alias = "firstPageOnly", skip_serializing_if = "Option::is_none")]
    pub first_page_only: Option<bool>,
    #[serde(default)]
    pub layout: String,
    #[serde(default, alias = "logoSize")]
    pub logo_size: String,
    #[serde(default, alias = "logoLeftAssetId", skip_serializing_if = "Option::is_none")]
    pub logo_left_asset_id: Option<String>,
    #[serde(default, alias = "logoRightAssetId", skip_serializing_if = "Option::is_none")]
    pub logo_right_asset_id: Option<String>,
    #[serde(default)]
    pub line1: String,
    #[serde(default)]
    pub line2: String,
    #[serde(default)]
    pub line3: String,
    #[serde(default, alias = "borderStyle")]
    pub border_style: String,
}

impl Default for LetterheadDto {
    fn default() -> Self {
        Self {
            preset: None,
            banner_width_mm: None,
            banner_height_mm: None,
            banner_top_mm: None,
            first_page_only: None,
            layout: "left".to_owned(),
            logo_size: "md".to_owned(),
            logo_left_asset_id: None,
            logo_right_asset_id: None,
            line1: String::new(),
            line2: String::new(),
            line3: String::new(),
            border_style: "double".to_owned(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct SignatoryPresetDto {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub label: String,
    #[serde(default, alias = "roleTitle")]
    pub role_title: String,
    #[serde(default, alias = "signerName")]
    pub signer_name: String,
    #[serde(default, alias = "signerNip")]
    pub signer_nip: String,
    #[serde(default, alias = "signatureImageAssetId")]
    pub signature_image_asset_id: Option<String>,
    #[serde(default, alias = "isDefault")]
    pub is_default: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct DocumentSettingsDto {
    pub revision: i64,
    pub default_city: String,
    pub default_number_pattern: String,
    pub default_date_locale: String,
    pub footer_template: String,
    pub default_page_size: String,
    pub default_font_family: String,
    pub default_font_size_pt: i32,
    pub default_margins_mm: MarginsMm,
    pub default_letterhead: LetterheadDto,
    pub default_signatories: Vec<SignatoryPresetDto>,
    pub require_approved_before_issue: bool,
    pub require_letter_number: bool,
    pub allow_print_export: bool,
    pub allow_docx_export: bool,
    pub allow_docx_preview_when_disabled: bool,
}

impl Default for DocumentSettingsDto {
    fn default() -> Self {
        Self {
            revision: 0,
            default_city: "Jakarta".to_owned(),
            default_number_pattern: "{seq}/DOC/{year}".to_owned(),
            default_date_locale: "en".to_owned(),
            footer_template: "{{workspace_name}} · Receipt {{receipt_number}}".to_owned(),
            default_page_size: "A4".to_owned(),
            default_font_family: "Times New Roman".to_owned(),
            default_font_size_pt: 12,
            default_margins_mm: MarginsMm {
                top: 20.0,
                right: 20.0,
                bottom: 20.0,
                left: 25.0,
            },
            default_letterhead: LetterheadDto::default(),
            default_signatories: Vec::new(),
            require_approved_before_issue: false,
            require_letter_number: true,
            allow_print_export: true,
            allow_docx_export: true,
            allow_docx_preview_when_disabled: false,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct DocumentSettingsInput {
    #[serde(alias = "defaultCity")]
    pub default_city: String,
    #[serde(alias = "defaultNumberPattern")]
    pub default_number_pattern: String,
    #[serde(alias = "defaultDateLocale")]
    pub default_date_locale: String,
    #[serde(alias = "footerTemplate")]
    pub footer_template: String,
    #[serde(alias = "defaultPageSize")]
    pub default_page_size: String,
    #[serde(alias = "defaultFontFamily")]
    pub default_font_family: String,
    #[serde(alias = "defaultFontSizePt")]
    pub default_font_size_pt: i32,
    #[serde(alias = "defaultMarginsMm")]
    pub default_margins_mm: MarginsMm,
    #[serde(alias = "defaultLetterhead")]
    pub default_letterhead: LetterheadDto,
    #[serde(alias = "defaultSignatories")]
    pub default_signatories: Vec<SignatoryPresetDto>,
    #[serde(alias = "requireApprovedBeforeIssue")]
    pub require_approved_before_issue: bool,
    #[serde(alias = "requireLetterNumber")]
    pub require_letter_number: bool,
    #[serde(alias = "allowPrintExport")]
    pub allow_print_export: bool,
    #[serde(alias = "allowDocxExport")]
    pub allow_docx_export: bool,
    #[serde(alias = "allowDocxPreviewWhenDisabled")]
    pub allow_docx_preview_when_disabled: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct UpdateDocumentSettingsRequest {
    #[serde(default, alias = "expectedRevision")]
    pub expected_revision: Option<i64>,
    #[serde(flatten)]
    pub settings: DocumentSettingsInput,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DocumentSettingsResponse {
    pub settings: DocumentSettingsDto,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct FieldConditionDto {
    #[serde(default, alias = "fieldId")]
    pub field_id: String,
    #[serde(default)]
    pub operator: String,
    #[serde(default)]
    pub value: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct FieldRowDto {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub label: String,
    #[serde(default, alias = "valueTemplate")]
    pub value_template: String,
    #[serde(default)]
    pub condition: Option<FieldConditionDto>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct DocumentBlockDto {
    #[serde(default)]
    pub id: String,
    #[serde(default, rename = "type", alias = "blockType")]
    pub block_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, alias = "numberTemplate", skip_serializing_if = "Option::is_none")]
    pub number_template: Option<String>,
    #[serde(default, alias = "attachmentLabel", skip_serializing_if = "Option::is_none")]
    pub attachment_label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
    #[serde(default, alias = "recipientBlock", skip_serializing_if = "Option::is_none")]
    pub recipient_block: Option<String>,
    #[serde(default, alias = "showDateRight", skip_serializing_if = "Option::is_none")]
    pub show_date_right: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub align: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub intro: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rows: Option<Vec<FieldRowDto>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<String>,
    #[serde(default, alias = "omitSignatureDate", skip_serializing_if = "Option::is_none")]
    pub omit_signature_date: Option<bool>,
    #[serde(default, alias = "cityTemplate", skip_serializing_if = "Option::is_none")]
    pub city_template: Option<String>,
    #[serde(default, alias = "roleTitle", skip_serializing_if = "Option::is_none")]
    pub role_title: Option<String>,
    #[serde(default, alias = "signerName", skip_serializing_if = "Option::is_none")]
    pub signer_name: Option<String>,
    #[serde(default, alias = "signerNip", skip_serializing_if = "Option::is_none")]
    pub signer_nip: Option<String>,
    #[serde(default, alias = "signatureImageAssetId", skip_serializing_if = "Option::is_none")]
    pub signature_image_asset_id: Option<String>,
    #[serde(default, alias = "secondaryRoleTitle", skip_serializing_if = "Option::is_none")]
    pub secondary_role_title: Option<String>,
    #[serde(default, alias = "secondarySignerName", skip_serializing_if = "Option::is_none")]
    pub secondary_signer_name: Option<String>,
    #[serde(default, alias = "secondarySignerNip", skip_serializing_if = "Option::is_none")]
    pub secondary_signer_nip: Option<String>,
    #[serde(default, alias = "libraryAssetId", skip_serializing_if = "Option::is_none")]
    pub library_asset_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caption: Option<String>,
    #[serde(default, alias = "widthMm", skip_serializing_if = "Option::is_none")]
    pub width_mm: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub items: Option<Vec<String>>,
    #[serde(default, alias = "sizeMm", skip_serializing_if = "Option::is_none")]
    pub size_mm: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub columns: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cells: Option<Vec<Vec<String>>>,
    #[serde(default, alias = "useVerifiedRows", skip_serializing_if = "Option::is_none")]
    pub use_verified_rows: Option<bool>,
    #[serde(default, alias = "startNewPage", skip_serializing_if = "Option::is_none")]
    pub start_new_page: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub condition: Option<FieldConditionDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DocumentTemplateDto {
    pub id: Uuid,
    pub workspace_id: Uuid,
    pub asset_id: Uuid,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner_id: Option<Uuid>,
    pub name: String,
    pub is_default: bool,
    pub is_active: bool,
    pub priority: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub match_rule: Option<FieldConditionDto>,
    pub page_size: String,
    pub font_family: String,
    pub font_size_pt: i32,
    pub margins_mm: MarginsMm,
    pub default_number_pattern: String,
    pub letterhead: LetterheadDto,
    pub letterhead_source: String,
    pub date_locale: String,
    pub purpose: String,
    pub required_fields: Vec<String>,
    pub blocks: Vec<DocumentBlockDto>,
    pub revision: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_by: Option<Uuid>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct DocumentTemplateInput {
    #[serde(alias = "assetId")]
    pub asset_id: Option<Uuid>,
    pub name: Option<String>,
    #[serde(alias = "isDefault")]
    pub is_default: Option<bool>,
    #[serde(alias = "isActive")]
    pub is_active: Option<bool>,
    pub priority: Option<i32>,
    #[serde(alias = "matchRule")]
    pub match_rule: Option<FieldConditionDto>,
    pub purpose: Option<String>,
    #[serde(alias = "pageSize")]
    pub page_size: Option<String>,
    #[serde(alias = "fontFamily")]
    pub font_family: Option<String>,
    #[serde(alias = "fontSizePt")]
    pub font_size_pt: Option<i32>,
    #[serde(alias = "marginsMm")]
    pub margins_mm: Option<MarginsMm>,
    #[serde(alias = "defaultNumberPattern")]
    pub default_number_pattern: Option<String>,
    pub letterhead: Option<LetterheadDto>,
    #[serde(alias = "letterheadSource")]
    pub letterhead_source: Option<String>,
    #[serde(alias = "dateLocale")]
    pub date_locale: Option<String>,
    #[serde(alias = "requiredFields")]
    pub required_fields: Option<Vec<String>>,
    pub blocks: Option<Vec<DocumentBlockDto>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct PreviewDocxRequest {
    #[serde(default, alias = "templateId")]
    pub template_id: Option<Uuid>,
    #[serde(default)]
    pub template: Option<DocumentTemplateInput>,
    #[serde(default, alias = "assetId")]
    pub asset_id: Option<Uuid>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocxPreviewDownloadDto {
    pub file_name: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct CreateDocumentTemplateRequest {
    #[serde(flatten)]
    pub input: DocumentTemplateInput,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct UpdateDocumentTemplateRequest {
    #[serde(default, alias = "expectedRevision")]
    pub expected_revision: Option<i64>,
    #[serde(flatten)]
    pub input: DocumentTemplateInput,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DocumentTemplateResponse {
    pub template: DocumentTemplateDto,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DocumentTemplateListResponse {
    pub templates: Vec<DocumentTemplateDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DeleteDocumentTemplateResponse {
    pub deleted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DocumentStudioAbilitiesDto {
    pub create: bool,
    pub edit: bool,
    pub delete: bool,
}

#[laravel::query]
pub struct TemplateListQuery {
    pub asset_id: Option<String>,
    #[serde(rename = "assetId")]
    pub asset_id_camel: Option<String>,
    pub active_only: Option<String>,
}

#[laravel::query]
pub struct DocumentStudioPageQuery {
    pub asset_id: Option<String>,
}

#[laravel::query]
pub struct DeleteTemplateQuery {
    #[serde(alias = "expectedRevision")]
    pub expected_revision: Option<String>,
}
