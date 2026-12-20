use laravel::errors::Status;
use laravel::http::{IntoResponse, Request, Response, StatusCode};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::validation::InvalidInput;

#[derive(Debug, thiserror::Error, Status)]
pub enum AppError {
    #[error("{message}")]
    #[status(422)]
    Validation { field: &'static str, message: String },
    #[error("{message}")]
    #[status(422)]
    ValidationFailed { field: String, message: String },
    #[error("Invalid identifier.")]
    #[status(400)]
    InvalidId,
    #[error("Unauthorized.")]
    #[status(401)]
    Unauthorized,
    #[error("You are not allowed to perform this action.")]
    #[status(403)]
    Forbidden,
    #[error("Project not found.")]
    #[status(404)]
    ProjectNotFound,
    #[error("Role not found.")]
    #[status(404)]
    RoleNotFound,
    #[error("Workspace user not found.")]
    #[status(404)]
    WorkspaceUserNotFound,
    #[error("Workspace not found.")]
    #[status(404)]
    WorkspaceNotFound,
    #[error("Asset not found.")]
    #[status(404)]
    AssetNotFound,
    #[error("Link not found.")]
    #[status(404)]
    LinkNotFound,
    #[error("Invalid password.")]
    #[status(401)]
    InvalidPassword,
    #[error("Current password is incorrect.")]
    #[status(401)]
    InvalidCredentials,
    #[error("Too many requests.")]
    #[status(429)]
    RateLimited,
    #[error("Rate limit is unavailable")]
    #[status(503)]
    RateLimitUnavailable,
    #[error("short link is inactive or its published version changed")]
    #[status(410)]
    LinkUnavailable,
    #[error("short link has expired")]
    #[status(410)]
    LinkExpired,
    #[error("short link click limit reached")]
    #[status(410)]
    LinkLimitReached,
    #[error("{0}")]
    #[status(422)]
    UnsafeUrl(String),
    #[error("draft revision conflict")]
    #[status(409)]
    Conflict,
    #[error("invalid JSON body")]
    #[status(400)]
    InvalidJson,
    #[error("{0}")]
    #[status(400)]
    InvalidRequest(String),
    #[error("Choose a valid project")]
    #[status(400)]
    InvalidProject,
    #[error("Workspace insights are unavailable. Retry; no illustrative data is substituted.")]
    #[status(503)]
    OverviewUnavailable,
    #[error("Message templates could not be loaded")]
    #[status(503)]
    TemplatesUnavailable,
    #[error("Message templates could not be saved")]
    #[status(409)]
    TemplatesNotSaved,
    #[error("Failed to generate QR code.")]
    #[status(500)]
    QrError,
    #[error("{0}")]
    #[status(400)]
    ParseFailed(String),
    #[error("Dataset not found.")]
    #[status(404)]
    DatasetNotFound,
    #[error("Option list not found.")]
    #[status(404)]
    OptionListNotFound,
    #[error("version conflict")]
    #[status(409)]
    VersionConflict,
    #[error("Reload the option list before editing.")]
    #[status(400)]
    InvalidVersion,
    #[error("Failed to parse JSON body")]
    #[status(400)]
    InvalidBody,
    #[error("official list exists")]
    #[status(409)]
    OfficialListExists,
    #[error("official option list exists")]
    #[status(409)]
    OfficialOptionListExists,
    #[error("publication conflict")]
    #[status(409)]
    PublicationConflict,
    #[error("invalid publication")]
    #[status(422)]
    InvalidPublication,
    #[error("dataset is in use")]
    #[status(409)]
    DatasetInUse,
    #[error("Failed to perform dataset lookup")]
    #[status(500)]
    LookupFailed,
    #[error("Field is not a configured master lookup field")]
    #[status(400)]
    InvalidField,
    #[error("This lookup is temporarily unavailable. Please try again later.")]
    #[status(503)]
    LookupUnavailable,
    #[error("Email verification is unavailable for this lookup")]
    #[status(503)]
    LookupOtpUnavailable,
    #[error("Email verification is temporarily unavailable")]
    #[status(503)]
    LookupOtpTemporary,
    #[error("Verify your email before using this lookup")]
    #[status(403)]
    LookupAuthRequired,
    #[error("The code is invalid or expired")]
    #[status(403)]
    InvalidCode,
    #[error("Invalid service calendar")]
    #[status(400)]
    InvalidCalendarRequest,
    #[error("Invalid service calendar schedule")]
    #[status(422)]
    InvalidCalendar,
    #[error("Service calendar is unavailable")]
    #[status(503)]
    CalendarUnavailable,
    #[error("Stage tag catalog changed")]
    #[status(409)]
    StageTagConflict,
    #[error("tag name is already in use")]
    #[status(409)]
    TagNameInUse,
    #[error("tag is in use")]
    #[status(409)]
    TagInUse,
    #[error("Stage tag not found")]
    #[status(404)]
    StageTagNotFound,
    #[error("invalid stage tag request")]
    #[status(400)]
    StageTagBadRequest,
    #[error("invalid stage tag")]
    #[status(422)]
    InvalidStageTag,
    #[error("Stage tags are temporarily unavailable")]
    #[status(503)]
    StageTagsUnavailable,
    #[error("Request not found or link expired")]
    #[status(404)]
    TrackingNotFound,
    #[error("Request tracking is temporarily unavailable")]
    #[status(503)]
    TrackingUnavailable,
    #[error("Page not found.")]
    #[status(404)]
    PageNotFound,
    #[error("Published microsite not found.")]
    #[status(404)]
    MicrositeNotFound,
    #[error("Block ID is required.")]
    #[status(400)]
    MissingBlockId,
    #[error("Block not found or inactive.")]
    #[status(400)]
    InvalidBlockId,
    #[error("Too many requests.")]
    #[status(429)]
    ClickRateLimited,
    #[error("Unlock this microsite first.")]
    #[status(403)]
    MicrositeLocked,
    #[error("kind must be image or video")]
    #[status(400)]
    InvalidMicrositeMediaKind,
    #[error("A file field is required")]
    #[status(400)]
    MissingMicrositeMediaFile,
    #[error("unsupported media type")]
    #[status(415)]
    UnsupportedMicrositeMedia,
    #[error("This microsite reached its media quota")]
    #[status(413)]
    MicrositeMediaQuotaExceeded,
    #[error("Media not found")]
    #[status(404)]
    MicrositeMediaNotFound,
    #[error("Asset is not a microsite")]
    #[status(400)]
    InvalidMicrositeAssetType,
    #[error("Media storage is not configured")]
    #[status(503)]
    MicrositeMediaUnavailable,
    #[error("Download token does not match this attachment.")]
    #[status(403)]
    TokenMismatch,
    #[error("Use valid presentation settings")]
    #[status(400)]
    InvalidPresentation,
    #[error("Your presentation changed elsewhere. Reload it before saving.")]
    #[status(409)]
    PresentationChanged,
    #[error("Presentation settings could not be loaded or saved. Retry safely.")]
    #[status(503)]
    PresentationUnavailable,
    #[error("Use a valid dashboard definition")]
    #[status(400)]
    InvalidDashboard,
    #[error("Dashboard could not be loaded. Retry safely.")]
    #[status(503)]
    DashboardUnavailable,
    #[error("Use a valid response query.")]
    #[status(400)]
    InvalidQuery,
    #[error("Query is too large.")]
    #[status(422)]
    QueryTooLarge,
    #[error("Responses could not be loaded. Retry; no empty result has been substituted.")]
    #[status(503)]
    ResponseQueryUnavailable,
    #[error("Choose a member in this workspace.")]
    #[status(400)]
    InvalidMember,
    #[error("Invalid service grant.")]
    #[status(422)]
    MemberGrantInvalid,
    #[error("Grant not found.")]
    #[status(404)]
    MemberGrantNotFound,
    #[error("field_id is required for public uploads")]
    #[status(400)]
    MissingSubmissionFieldId,
    #[error("Specified field_id is not a valid file field for this form")]
    #[status(400)]
    InvalidSubmissionFileField,
    #[error("A file part named 'file' is required")]
    #[status(400)]
    MissingSubmissionFile,
    #[error("Only JPEG and PNG images are accepted")]
    #[status(400)]
    ProhibitedSubmissionFileType,
    #[error("Invalid uploaded file")]
    #[status(400)]
    InvalidSubmissionFile,
    #[error("Failed to store uploaded file")]
    #[status(500)]
    SubmissionUploadFailed,
    #[error("Attachment not found")]
    #[status(404)]
    SubmissionFileNotFound,
    #[error("Incorrect passcode.")]
    #[status(401)]
    InvalidPasscode,
    #[error("Protected block not found.")]
    #[status(404)]
    BlockNotFound,
    #[error("Unlock is unavailable.")]
    #[status(503)]
    UnlockUnavailable,
    #[error("URL query parameter is required")]
    #[status(400)]
    MissingMapUrl,
    #[error("A valid HTTPS URL on the standard port is required")]
    #[status(400)]
    InvalidMapUrl,
    #[error("Only Google Maps URLs are supported")]
    #[status(400)]
    UnsupportedMapDomain,
    #[error("Failed to resolve Google Maps link")]
    #[status(502)]
    MapUpstreamError,
    #[error("Failed to build Google Maps request")]
    #[status(500)]
    MapRequestFailed,
    #[error("Too many map resolution requests. Please wait a moment.")]
    #[status(429)]
    MapRateLimited,
    #[error("Review checks are invalid.")]
    #[status(422)]
    InvalidReviewChecks,
    #[error("Review evidence is required.")]
    #[status(422)]
    ReviewEvidenceRequired,
    #[error("Review check note is required.")]
    #[status(422)]
    ReviewCheckNoteRequired,
    #[error("Not applicable is not allowed for this review criterion.")]
    #[status(422)]
    ReviewNotApplicableForbidden,
    #[error("Review is incomplete.")]
    #[status(422)]
    ReviewIncomplete,
    #[error("Page template not found.")]
    #[status(404)]
    PageTemplateNotFound,
    #[error("Choose available evidence for this review criterion.")]
    #[status(422)]
    InvalidReviewEvidence,
    #[error("Include the latest clarification reply as evidence.")]
    #[status(422)]
    ReviewLatestReplyRequired,
    #[error("{message}")]
    #[status(400)]
    BootstrapValidation { field: &'static str, message: String },
    #[error("Bootstrap has already been completed.")]
    #[status(409)]
    AlreadyInitialized,
    #[error("Bootstrap failed.")]
    #[status(500)]
    BootstrapFailed,
    #[error("form is outside its schedule")]
    #[status(403)]
    ScheduleClosed,
    #[error("form is not accepting responses")]
    #[status(403)]
    FormClosed,
    #[error("page is locked")]
    #[status(403)]
    PageLocked,
    #[error("Invalid password.")]
    #[status(403)]
    PageInvalidPassword,
    #[error("Sign in with Google to continue.")]
    #[status(403)]
    VisitorSignInRequired,
    #[error("submission conflict")]
    #[status(409)]
    SubmissionConflict,
    #[error("idempotency conflict")]
    #[status(409)]
    IdempotencyConflict,
    #[error("a response with this unique key already exists")]
    #[status(409)]
    UniqueKeyDuplicate,
    #[error("revision conflict")]
    #[status(409)]
    RevisionConflict,
    #[error("Submission not found.")]
    #[status(404)]
    SubmissionNotFound,
    #[error("Submission not found.")]
    #[status(404)]
    AnonymizeSubmissionNotFound,
    #[error("Failed to anonymize submission.")]
    #[status(500)]
    AnonymizeFailed,
    #[error("Note is required.")]
    #[status(400)]
    AddNoteFailed,
    #[error("Receipt not found")]
    #[status(404)]
    ReceiptNotFound,
    #[error("Ticket not found")]
    #[status(404)]
    TicketNotFound,
    #[error("Ticket has been revoked")]
    #[status(410)]
    TicketRevoked,
    #[error("Ticket has already been revoked")]
    #[status(409)]
    TicketAlreadyRevoked,
    #[error("Ticket belongs to a different event")]
    #[status(409)]
    TicketEventMismatch {
        actual_asset_id: Uuid,
        event_title: Option<String>,
    },
    #[error("The staff PIN is invalid or expired")]
    #[status(403)]
    CheckinPinInvalid,
    #[error("Check-in is not available for this event")]
    #[status(403)]
    CheckinDisabled,
    #[error("The registration is not eligible for check-in under its original form policy")]
    #[status(409)]
    NotApproved,
    #[error("This registration has already been checked in")]
    #[status(409)]
    AlreadyCheckedIn,
    #[error(
        "The original form version does not contain a verifiable ticket policy. Ask an administrator to review the registration."
    )]
    #[status(409)]
    TicketPolicyUnavailable,
    #[error("A submission UUID or ticket token is required")]
    #[status(400)]
    InvalidTicket,
    #[error("Submission not found for this event")]
    #[status(404)]
    CheckinSubmissionNotFound,
    #[error("Failed to revoke ticket")]
    #[status(500)]
    TicketRevokeFailed,
    #[error("Check-in failed")]
    #[status(500)]
    CheckinFailed,
    #[error("review conflict")]
    #[status(409)]
    ReviewConflict,
    #[error("invalid review action")]
    #[status(422)]
    InvalidReview,
    #[error("submission review is already final")]
    #[status(409)]
    ReviewFinal,
    #[error("another reviewer owns this submission")]
    #[status(403)]
    ReviewNotOwner,
    #[error("review has not started for this submission")]
    #[status(422)]
    ReviewNotStarted,
    #[error("invalid information request")]
    #[status(422)]
    InvalidInformationRequest,
    #[error("unknown or duplicate review criterion")]
    #[status(422)]
    InvalidReviewCriterion,
    #[error("invalid information request payload")]
    #[status(400)]
    InvalidPayload,
    #[error("HTML is too large")]
    #[status(400)]
    HtmlTooLarge,
    #[error("Too many HTML form fields")]
    #[status(400)]
    TooManyHtmlFields,
    #[error("Reserved HTML field name")]
    #[status(400)]
    PrototypePollution,
    #[error("HTML validation failed")]
    #[status(400)]
    HtmlValidationFailed,
    #[error("Readiness could not be checked. No publication was created.")]
    #[status(503)]
    ReadinessUnavailable,
    #[error("malformed file ID")]
    #[status(400)]
    InvalidFileId,
    #[error("Clarification not found")]
    #[status(404)]
    ClarificationNotFound,
    #[error("Clarification grant expired")]
    #[status(410)]
    ClarificationExpired,
    #[error("Clarification grant already used")]
    #[status(409)]
    ClarificationAlreadyUsed,
    #[error("missing clarification token")]
    #[status(400)]
    ClarificationMissingToken,
    #[error("missing multipart file")]
    #[status(400)]
    ClarificationInvalidFile,
    #[error("file exceeds the size limit")]
    #[status(400)]
    ClarificationFileTooLarge,
    #[error("unsupported media type")]
    #[status(422)]
    ClarificationUnsupportedMedia,
    #[error("Failed to upload file. Please try again.")]
    #[status(500)]
    ClarificationUploadFailed,
    #[error("Reply persistence failed")]
    #[status(500)]
    ClarificationSubmitFailed,
    #[error("The request was not saved. Reload before retrying.")]
    #[status(503)]
    ClarificationCreateFailed,
    #[error("Review is unavailable")]
    #[status(503)]
    ReviewUnavailable,
    #[error("Invalid reassignment selection or target")]
    #[status(422)]
    InvalidDelegate,
    #[error("Unable to load reviewer data")]
    #[status(503)]
    QueryFailed,
    #[error("Bulk reassignment could not be completed")]
    #[status(503)]
    ReassignFailed,
    #[error("Only Super Admin can access snapshot history")]
    #[status(403)]
    SnapshotAccessDenied,
    #[error("Snapshot is unavailable")]
    #[status(404)]
    SnapshotUnavailable,
    #[error("Failed to trigger snapshot")]
    #[status(500)]
    SnapshotFailed,
    #[error("Invalid governance entity")]
    #[status(400)]
    InvalidEntity,
    #[error("Invalid governance form")]
    #[status(400)]
    InvalidForm,
    #[error("CSV file is required")]
    #[status(400)]
    FileRequired,
    #[error("Failed to read CSV file")]
    #[status(400)]
    FileReadError,
    #[error("CSV parse error")]
    #[status(400)]
    ParseError,
    #[error("Either raw_csv or rows must be provided")]
    #[status(400)]
    DataRequired,
    #[error("Governance validation failed")]
    #[status(400)]
    ImportValidationFailed,
    #[error("Bulk import could not be committed")]
    #[status(400)]
    CommitFailed,
    #[error("Failed to reset workspace")]
    #[status(500)]
    ResetFailed,
    #[error("The request was saved but the public link could not be built.")]
    #[status(503)]
    ClarificationLinkUnavailable,
    #[error("Clarification attachments could not be loaded")]
    #[status(503)]
    AttachmentsUnavailable,
    #[error("Clarification session unavailable")]
    #[status(500)]
    ClarificationServerError,
    #[error("Invalid discussion cursor")]
    #[status(400)]
    InvalidCursor,
    #[error("Discussion is temporarily unavailable")]
    #[status(503)]
    DiscussionUnavailable,
    #[error("Discussion operation failed")]
    #[status(500)]
    DiscussionFailed,
    #[error("Invalid discussion attachments")]
    #[status(422)]
    DiscussionInvalidAttachments,
    #[error("Discussion attachment not found")]
    #[status(404)]
    DiscussionAttachmentNotFound,
    #[error("Invalid discussion link")]
    #[status(401)]
    LinkInvalid,
    #[error("Invalid CSRF token")]
    #[status(403)]
    CsrfError,
    #[error("rejection reason is required")]
    #[status(422)]
    RejectionBasisRequired,
    #[error("acknowledge the impact before reopening")]
    #[status(422)]
    ReopenImpactRequired,
    #[error("unsupported export format")]
    #[status(400)]
    UnsupportedFormat,
    #[error("export queue full")]
    #[status(429)]
    ExportQueueFull,
    #[error("Export is disabled for this published report")]
    #[status(403)]
    ExportDisabled,
    #[error("export too large")]
    #[status(422)]
    ExportTooLarge,
    #[error("Export download token has expired")]
    #[status(410)]
    TokenExpired,
    #[error("The token is invalid or expired.")]
    #[status(400)]
    InvalidToken,
    #[error("Action token is required")]
    #[status(400)]
    MissingActionToken,
    #[error("Unrecognized action in token payload")]
    #[status(400)]
    InvalidAction,
    #[error("Action token signing is not configured")]
    #[status(500)]
    ActionConfigError,
    #[error("Sign in and review the current evidence. A notification link cannot make or reopen a decision.")]
    #[status(403)]
    AuthenticatedReviewRequired,
    #[error("Failed to export submissions")]
    #[status(500)]
    ExportFailed,
    #[error("You are not authorized to download this export")]
    #[status(403)]
    ExportDownloadForbidden,
    #[error("Export file not found")]
    #[status(404)]
    ExportFileNotFound,
    #[error("Export job not found.")]
    #[status(404)]
    ExportJobNotFound,
    #[error("Job not found.")]
    #[status(404)]
    JobNotFound,
    #[error("Job changed. Reload and try again.")]
    #[status(409)]
    JobConflict,
    #[error("Retry may deliver the email twice. Confirm duplicate delivery to continue.")]
    #[status(422)]
    DuplicateDeliveryRisk,
    #[error("{0}")]
    #[status(400)]
    AcceptFailed(String),
    #[error("invitation not found")]
    #[status(404)]
    InvitationNotFound,
    #[error("This invitation is no longer pending. Refresh to see the current invitations.")]
    #[status(409)]
    InvitationNotPending,
    #[error("{0}")]
    #[status(400)]
    InvalidInvitation(String),
    #[error("Invitation token is required")]
    #[status(400)]
    InvitationTokenRequired,
    #[error("invitation auth required")]
    #[status(401)]
    InvitationAuthRequired,
    #[error("API token not found")]
    #[status(404)]
    ApiTokenNotFound,
    #[error("{0}")]
    #[status(400)]
    InvalidInput(String),
    #[error("This feature is disabled for this workspace.")]
    #[status(403)]
    FeatureDisabled,
    #[error("document template not found")]
    #[status(404)]
    DocumentTemplateNotFound,
    #[error("format is disabled")]
    #[status(403)]
    FormatDisabled,
    #[error("letter number is required")]
    #[status(422)]
    LetterNumberRequired,
    #[error("letter number is already in use")]
    #[status(409)]
    LetterNumberInUse,
    #[error("signer name and title are required")]
    #[status(422)]
    SignerRequired,
    #[error("confirm the signature image before issuing")]
    #[status(422)]
    SignatureConfirmRequired,
    #[error("submission has been anonymized")]
    #[status(409)]
    SubmissionAnonymized,
    #[error("submission has been rejected")]
    #[status(409)]
    SubmissionRejected,
    #[error("submission must be approved before issuing")]
    #[status(409)]
    ApprovalRequired,
    #[error("issuance inputs or render changed")]
    #[status(409)]
    IssuanceInputsChanged,
    #[error("file is too large")]
    #[status(413)]
    FileTooLarge,
    #[error("file not found")]
    #[status(404)]
    LibraryAssetNotFound,
    #[error("unsupported file type")]
    #[status(400)]
    UnsupportedFileType,
    #[error("A share slug is required")]
    #[status(400)]
    LibraryInvalidSlug,
    #[error("This public link slug is already in use")]
    #[status(409)]
    LibrarySlugTaken,
    #[error("This public link has expired")]
    #[status(410)]
    LibraryLinkExpired,
    #[error("A password is required")]
    #[status(401)]
    LibraryPasswordRequired,
    #[error("Incorrect password")]
    #[status(401)]
    LibraryInvalidPassword,
    #[error("Download limit reached")]
    #[status(410)]
    LibraryDownloadLimit,
    #[error("Download is disabled for this link")]
    #[status(403)]
    LibraryDownloadDisabled,
    #[error("Confirmation required to delete sample data.")]
    #[status(400)]
    ConfirmationRequired,
    #[error("Maintenance changed. Refresh before trying again.")]
    #[status(409)]
    MaintenanceConflict,
    #[error("maintenance is in progress; keep your input and try again later")]
    #[status(503)]
    MaintenanceActive,
    #[error("Maintenance status is unavailable. Keep your input and try again later.")]
    #[status(503)]
    MaintenanceUnavailable,
    #[error("{0}")]
    #[status(502)]
    ChannelDeliveryFailed(String),
    #[error("The asset must have a published ID-scoped report")]
    #[status(409)]
    ReportNotPublished,
    #[error("Report grant not found")]
    #[status(404)]
    ReportGrantNotFound,
    #[error("Trash is unavailable. Retry after a moment.")]
    #[status(503)]
    TrashUnavailable,
    #[error("Confirmation phrase does not match.")]
    #[status(400)]
    PhraseMismatch,
    #[error("Invalid asset UUID")]
    #[status(400)]
    InvalidAssetId,
    #[error("Invalid grant UUID")]
    #[status(400)]
    InvalidGrantId,
    #[error("Report slug is required")]
    #[status(400)]
    InvalidSlug,
    #[error("Shared report is not available")]
    #[status(404)]
    ReportDisabled,
    #[error("Shared report is not enabled for this asset")]
    #[status(404)]
    ReportNotEnabled,
    #[error("This report is currently not accessible according to its schedule")]
    #[status(403)]
    ScheduleRestricted,
    #[error("This report is password protected")]
    #[status(401)]
    PasswordRequired,
    #[error("Password is required to unlock this report")]
    #[status(401)]
    UnlockPasswordRequired,
    #[error("Password is required to export this report")]
    #[status(401)]
    ExportPasswordRequired,
    #[error("Incorrect password")]
    #[status(401)]
    ReportInvalidPassword,
    #[error("The supplied report identity could not be verified")]
    #[status(401)]
    InvalidReportIdentity,
    #[error("This report requires an authorized record grant")]
    #[status(403)]
    GrantRequired,
    #[error("grant invalid")]
    #[status(403)]
    GrantInvalid,
    #[error("The submission is not eligible for this report")]
    #[status(403)]
    SubmissionNotEligible,
    #[error("invalid date")]
    #[status(400)]
    InvalidDate,
    #[error("{0}")]
    #[status(400)]
    InvalidBodyMessage(String),
    #[error("Rate limiter is unavailable")]
    #[status(503)]
    ServiceUnavailable,
    #[error("An internal error occurred")]
    #[status(500)]
    InternalError,
    #[error("Internal server error.")]
    #[status(500)]
    Internal(String),
}

impl AppError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Validation { .. } => "VALIDATION_ERROR",
            Self::ValidationFailed { .. } => "VALIDATION_FAILED",
            Self::InvalidId => "INVALID_ID",
            Self::Unauthorized => "UNAUTHORIZED",
            Self::Forbidden => "FORBIDDEN",
            Self::ProjectNotFound => "PROJECT_NOT_FOUND",
            Self::RoleNotFound => "ROLE_NOT_FOUND",
            Self::WorkspaceUserNotFound => "WORKSPACE_USER_NOT_FOUND",
            Self::WorkspaceNotFound => "WORKSPACE_NOT_FOUND",
            Self::AssetNotFound | Self::LinkNotFound => "NOT_FOUND",
            Self::InvalidPassword => "INVALID_PASSWORD",
            Self::InvalidCredentials => "INVALID_CREDENTIALS",
            Self::RateLimited => "RATE_LIMITED",
            Self::RateLimitUnavailable => "RATE_LIMIT_UNAVAILABLE",
            Self::LinkUnavailable => "LINK_UNAVAILABLE",
            Self::LinkExpired => "LINK_EXPIRED",
            Self::LinkLimitReached => "LINK_LIMIT_REACHED",
            Self::UnsafeUrl(_) => "UNSAFE_URL",
            Self::Conflict => "CONFLICT",
            Self::InvalidJson => "INVALID_JSON",
            Self::InvalidRequest(_) => "INVALID_REQUEST",
            Self::InvalidProject => "INVALID_PROJECT",
            Self::OverviewUnavailable => "OVERVIEW_UNAVAILABLE",
            Self::TemplatesUnavailable => "TEMPLATES_UNAVAILABLE",
            Self::TemplatesNotSaved => "TEMPLATES_NOT_SAVED",
            Self::QrError => "QR_ERROR",
            Self::ParseFailed(_) => "PARSE_FAILED",
            Self::DatasetNotFound => "NOT_FOUND",
            Self::OptionListNotFound => "NOT_FOUND",
            Self::VersionConflict => "VERSION_CONFLICT",
            Self::InvalidVersion => "INVALID_VERSION",
            Self::InvalidBody => "INVALID_BODY",
            Self::HtmlTooLarge => "HTML_TOO_LARGE",
            Self::TooManyHtmlFields => "TOO_MANY_FIELDS",
            Self::PrototypePollution => "PROTOTYPE_POLLUTION",
            Self::HtmlValidationFailed => "VALIDATION_FAILED",
            Self::ReadinessUnavailable => "READINESS_UNAVAILABLE",
            Self::OfficialListExists => "OFFICIAL_LIST_EXISTS",
            Self::OfficialOptionListExists => "OFFICIAL_OPTION_LIST_EXISTS",
            Self::PublicationConflict => "PUBLICATION_CONFLICT",
            Self::InvalidPublication => "INVALID_PUBLICATION",
            Self::DatasetInUse => "DATASET_IN_USE",
            Self::LookupFailed => "LOOKUP_FAILED",
            Self::InvalidField => "INVALID_FIELD",
            Self::LookupUnavailable | Self::LookupOtpUnavailable | Self::LookupOtpTemporary => "LOOKUP_UNAVAILABLE",
            Self::LookupAuthRequired => "LOOKUP_AUTH_REQUIRED",
            Self::InvalidCode => "INVALID_CODE",
            Self::InvalidCalendarRequest | Self::InvalidCalendar => "INVALID_CALENDAR",
            Self::CalendarUnavailable => "CALENDAR_UNAVAILABLE",
            Self::StageTagConflict => "STAGE_TAG_CONFLICT",
            Self::TagNameInUse => "TAG_NAME_IN_USE",
            Self::TagInUse => "TAG_IN_USE",
            Self::StageTagNotFound => "STAGE_TAG_NOT_FOUND",
            Self::StageTagBadRequest | Self::InvalidStageTag => "INVALID_STAGE_TAG",
            Self::StageTagsUnavailable => "STAGE_TAGS_UNAVAILABLE",
            Self::TrackingNotFound => "TRACKING_NOT_FOUND",
            Self::TrackingUnavailable => "TRACKING_UNAVAILABLE",
            Self::PageNotFound => "PAGE_NOT_FOUND",
            Self::MicrositeNotFound => "MICROSITE_NOT_FOUND",
            Self::MissingBlockId => "MISSING_BLOCK_ID",
            Self::InvalidBlockId => "INVALID_BLOCK_ID",
            Self::ClickRateLimited | Self::MapRateLimited => "RATE_LIMIT_EXCEEDED",
            Self::MicrositeLocked => "MICROSITE_LOCKED",
            Self::InvalidMicrositeMediaKind => "INVALID_KIND",
            Self::MissingMicrositeMediaFile => "MISSING_FILE",
            Self::UnsupportedMicrositeMedia => "UNSUPPORTED_MEDIA_TYPE",
            Self::MicrositeMediaQuotaExceeded => "QUOTA_EXCEEDED",
            Self::MicrositeMediaNotFound => "NOT_FOUND",
            Self::InvalidMicrositeAssetType => "INVALID_ASSET_TYPE",
            Self::MicrositeMediaUnavailable => "MEDIA_UNAVAILABLE",
            Self::TokenMismatch => "TOKEN_MISMATCH",
            Self::InvalidPresentation => "INVALID_PRESENTATION",
            Self::PresentationChanged => "PRESENTATION_CHANGED",
            Self::PresentationUnavailable => "PRESENTATION_UNAVAILABLE",
            Self::InvalidDashboard => "INVALID_DASHBOARD",
            Self::DashboardUnavailable => "DASHBOARD_UNAVAILABLE",
            Self::InvalidQuery => "INVALID_QUERY",
            Self::QueryTooLarge => "QUERY_TOO_LARGE",
            Self::ResponseQueryUnavailable => "RESPONSE_QUERY_UNAVAILABLE",
            Self::InvalidMember => "INVALID_MEMBER",
            Self::MemberGrantInvalid => "MEMBER_GRANT_INVALID",
            Self::MemberGrantNotFound => "NOT_FOUND",
            Self::MissingSubmissionFieldId => "MISSING_FIELD_ID",
            Self::InvalidSubmissionFileField => "INVALID_FIELD",
            Self::MissingSubmissionFile => "MISSING_FILE",
            Self::ProhibitedSubmissionFileType => "PROHIBITED_FILE_TYPE",
            Self::InvalidSubmissionFile => "INVALID_FILE",
            Self::SubmissionUploadFailed => "UPLOAD_FAILED",
            Self::SubmissionFileNotFound => "NOT_FOUND",
            Self::InvalidPasscode => "INVALID_PASSCODE",
            Self::BlockNotFound => "NOT_FOUND",
            Self::UnlockUnavailable => "UNAVAILABLE",
            Self::MissingMapUrl | Self::InvalidMapUrl => "INVALID_URL",
            Self::UnsupportedMapDomain => "UNSUPPORTED_DOMAIN",
            Self::MapUpstreamError => "UPSTREAM_ERROR",
            Self::MapRequestFailed => "REQUEST_FAILED",
            Self::InvalidReviewChecks => "INVALID_REVIEW_CHECKS",
            Self::ReviewEvidenceRequired => "REVIEW_EVIDENCE_REQUIRED",
            Self::ReviewCheckNoteRequired => "REVIEW_CHECK_NOTE_REQUIRED",
            Self::ReviewNotApplicableForbidden => "REVIEW_NOT_APPLICABLE_FORBIDDEN",
            Self::ReviewIncomplete => "REVIEW_INCOMPLETE",
            Self::PageTemplateNotFound => "PAGE_TEMPLATE_NOT_FOUND",
            Self::InvalidReviewEvidence => "INVALID_REVIEW_EVIDENCE",
            Self::ReviewLatestReplyRequired => "REVIEW_LATEST_REPLY_REQUIRED",
            Self::BootstrapValidation { .. } => "VALIDATION_ERROR",
            Self::AlreadyInitialized => "ALREADY_INITIALIZED",
            Self::BootstrapFailed => "BOOTSTRAP_FAILED",
            Self::ScheduleClosed => "SCHEDULE_CLOSED",
            Self::FormClosed => "FORM_CLOSED",
            Self::PageLocked => "PAGE_LOCKED",
            Self::PageInvalidPassword => "INVALID_PASSWORD",
            Self::VisitorSignInRequired => "VISITOR_SIGN_IN_REQUIRED",
            Self::SubmissionConflict => "SUBMISSION_CONFLICT",
            Self::IdempotencyConflict => "IDEMPOTENCY_CONFLICT",
            Self::UniqueKeyDuplicate => "UNIQUE_KEY_DUPLICATE",
            Self::RevisionConflict => "REVISION_CONFLICT",
            Self::SubmissionNotFound | Self::CheckinSubmissionNotFound => "NOT_FOUND",
            Self::AnonymizeSubmissionNotFound => "SUBMISSION_NOT_FOUND",
            Self::AnonymizeFailed => "ANONYMIZE_FAILED",
            Self::AddNoteFailed => "ADD_NOTE_FAILED",
            Self::ReceiptNotFound => "RECEIPT_NOT_FOUND",
            Self::TicketNotFound => "TICKET_NOT_FOUND",
            Self::TicketRevoked | Self::TicketAlreadyRevoked => "TICKET_REVOKED",
            Self::TicketEventMismatch { .. } => "TICKET_EVENT_MISMATCH",
            Self::CheckinPinInvalid => "CHECKIN_PIN_INVALID",
            Self::CheckinDisabled => "CHECKIN_DISABLED",
            Self::NotApproved => "NOT_APPROVED",
            Self::AlreadyCheckedIn => "ALREADY_CHECKED_IN",
            Self::TicketPolicyUnavailable => "TICKET_POLICY_UNAVAILABLE",
            Self::InvalidTicket => "INVALID_TICKET",
            Self::TicketRevokeFailed => "TICKET_REVOKE_FAILED",
            Self::CheckinFailed => "CHECKIN_FAILED",
            Self::ReviewConflict => "REVIEW_CONFLICT",
            Self::InvalidReview => "INVALID_REVIEW",
            Self::ReviewFinal => "REVIEW_FINAL",
            Self::ReviewNotOwner => "REVIEW_NOT_OWNER",
            Self::ReviewNotStarted => "REVIEW_NOT_STARTED",
            Self::InvalidInformationRequest => "INVALID_INFORMATION_REQUEST",
            Self::InvalidReviewCriterion => "INVALID_REVIEW_CRITERION",
            Self::InvalidPayload => "INVALID_PAYLOAD",
            Self::InvalidFileId => "INVALID_FILE_ID",
            Self::ClarificationNotFound => "NOT_FOUND",
            Self::ClarificationExpired => "EXPIRED",
            Self::ClarificationAlreadyUsed => "ALREADY_USED",
            Self::ClarificationMissingToken => "MISSING_TOKEN",
            Self::ClarificationInvalidFile => "INVALID_FILE",
            Self::ClarificationFileTooLarge | Self::FileTooLarge => "FILE_TOO_LARGE",
            Self::ClarificationUnsupportedMedia => "UNSUPPORTED_MEDIA",
            Self::ClarificationUploadFailed => "UPLOAD_FAILED",
            Self::ClarificationSubmitFailed => "SUBMIT_FAILED",
            Self::ClarificationCreateFailed => "CREATE_FAILED",
            Self::ReviewUnavailable => "REVIEW_UNAVAILABLE",
            Self::InvalidDelegate => "INVALID_DELEGATE",
            Self::QueryFailed => "QUERY_FAILED",
            Self::ReassignFailed => "REASSIGN_FAILED",
            Self::SnapshotAccessDenied | Self::SnapshotUnavailable => "SNAPSHOT_UNAVAILABLE",
            Self::SnapshotFailed => "SNAPSHOT_FAILED",
            Self::InvalidEntity => "INVALID_ENTITY",
            Self::InvalidForm => "INVALID_FORM",
            Self::FileRequired => "FILE_REQUIRED",
            Self::FileReadError => "FILE_READ_ERROR",
            Self::ParseError => "PARSE_ERROR",
            Self::DataRequired => "DATA_REQUIRED",
            Self::ImportValidationFailed => "VALIDATION_ERROR",
            Self::CommitFailed => "COMMIT_FAILED",
            Self::ResetFailed => "RESET_FAILED",
            Self::ClarificationLinkUnavailable => "LINK_UNAVAILABLE",
            Self::AttachmentsUnavailable => "ATTACHMENTS_UNAVAILABLE",
            Self::ClarificationServerError => "SERVER_ERROR",
            Self::InvalidCursor => "INVALID_CURSOR",
            Self::DiscussionUnavailable => "DISCUSSION_UNAVAILABLE",
            Self::DiscussionFailed => "DISCUSSION_FAILED",
            Self::DiscussionInvalidAttachments => "INVALID_ATTACHMENTS",
            Self::DiscussionAttachmentNotFound => "NOT_FOUND",
            Self::LinkInvalid => "LINK_INVALID",
            Self::CsrfError => "CSRF_ERROR",
            Self::RejectionBasisRequired => "REJECTION_BASIS_REQUIRED",
            Self::ReopenImpactRequired => "REOPEN_IMPACT_REQUIRED",
            Self::UnsupportedFormat => "UNSUPPORTED_FORMAT",
            Self::ExportQueueFull => "EXPORT_QUEUE_FULL",
            Self::ExportDisabled => "EXPORT_DISABLED",
            Self::ExportTooLarge => "EXPORT_TOO_LARGE",
            Self::TokenExpired => "TOKEN_EXPIRED",
            Self::InvalidToken => "INVALID_TOKEN",
            Self::MissingActionToken => "MISSING_TOKEN",
            Self::InvalidAction => "INVALID_ACTION",
            Self::ActionConfigError => "CONFIG_ERROR",
            Self::AuthenticatedReviewRequired => "AUTHENTICATED_REVIEW_REQUIRED",
            Self::ExportFailed => "EXPORT_FAILED",
            Self::ExportDownloadForbidden => "FORBIDDEN",
            Self::ExportFileNotFound => "NOT_FOUND",
            Self::ExportJobNotFound | Self::JobNotFound => "NOT_FOUND",
            Self::JobConflict => "JOB_CONFLICT",
            Self::DuplicateDeliveryRisk => "DUPLICATE_DELIVERY_RISK",
            Self::InvalidInvitation(_) => "INVALID_INVITATION",
            Self::InvitationNotFound => "INVITATION_NOT_FOUND",
            Self::InvitationNotPending => "INVITATION_NOT_PENDING",
            Self::AcceptFailed(_) => "ACCEPT_FAILED",
            Self::InvitationTokenRequired => "INVALID_TOKEN",
            Self::InvitationAuthRequired => "INVITATION_AUTH_REQUIRED",
            Self::ApiTokenNotFound => "NOT_FOUND",
            Self::InvalidInput(_) => "INVALID_INPUT",
            Self::FeatureDisabled => "FEATURE_DISABLED",
            Self::DocumentTemplateNotFound => "NOT_FOUND",
            Self::FormatDisabled => "FORMAT_DISABLED",
            Self::LetterNumberRequired => "LETTER_NUMBER_REQUIRED",
            Self::LetterNumberInUse => "LETTER_NUMBER_IN_USE",
            Self::SignerRequired => "SIGNER_REQUIRED",
            Self::SignatureConfirmRequired => "SIGNATURE_CONFIRM_REQUIRED",
            Self::SubmissionAnonymized => "SUBMISSION_ANONYMIZED",
            Self::SubmissionRejected => "SUBMISSION_REJECTED",
            Self::ApprovalRequired => "APPROVAL_REQUIRED",
            Self::IssuanceInputsChanged => "ISSUANCE_INPUTS_CHANGED",
            Self::LibraryAssetNotFound => "NOT_FOUND",
            Self::UnsupportedFileType => "UNSUPPORTED_FILE_TYPE",
            Self::LibraryInvalidSlug => "INVALID_SLUG",
            Self::LibrarySlugTaken => "SLUG_TAKEN",
            Self::LibraryLinkExpired => "LINK_EXPIRED",
            Self::LibraryPasswordRequired => "PASSWORD_REQUIRED",
            Self::LibraryInvalidPassword => "INVALID_PASSWORD",
            Self::LibraryDownloadLimit => "DOWNLOAD_LIMIT",
            Self::LibraryDownloadDisabled => "DOWNLOAD_DISABLED",
            Self::ConfirmationRequired => "CONFIRMATION_REQUIRED",
            Self::MaintenanceConflict => "MAINTENANCE_CONFLICT",
            Self::MaintenanceActive => "MAINTENANCE_ACTIVE",
            Self::MaintenanceUnavailable => "MAINTENANCE_UNAVAILABLE",
            Self::ChannelDeliveryFailed(_) => "CHANNEL_DELIVERY_FAILED",
            Self::ReportNotPublished => "REPORT_NOT_PUBLISHED",
            Self::ReportGrantNotFound => "NOT_FOUND",
            Self::TrashUnavailable => "TRASH_UNAVAILABLE",
            Self::PhraseMismatch => "PHRASE_MISMATCH",
            Self::InvalidAssetId | Self::InvalidGrantId => "INVALID_ID",
            Self::InvalidSlug => "INVALID_SLUG",
            Self::ReportDisabled | Self::ReportNotEnabled => "REPORT_DISABLED",
            Self::ScheduleRestricted => "SCHEDULE_RESTRICTED",
            Self::PasswordRequired | Self::UnlockPasswordRequired | Self::ExportPasswordRequired => "PASSWORD_REQUIRED",
            Self::ReportInvalidPassword => "INVALID_PASSWORD",
            Self::InvalidReportIdentity => "INVALID_REPORT_IDENTITY",
            Self::GrantRequired => "GRANT_REQUIRED",
            Self::GrantInvalid | Self::SubmissionNotEligible => "GRANT_INVALID",
            Self::InvalidDate => "INVALID_DATE",
            Self::InvalidBodyMessage(_) => "INVALID_BODY",
            Self::ServiceUnavailable => "SERVICE_UNAVAILABLE",
            Self::InternalError | Self::Internal(_) => "INTERNAL_ERROR",
        }
    }
}

impl From<laravel::Error> for AppError {
    fn from(error: laravel::Error) -> Self {
        tracing::error!(error = %error, "service operation failed");
        Self::Internal(error.to_string())
    }
}

/// Turns a service validation failure into a framework validation error so web forms
/// redirect back with their errors and old input instead of rendering a 422 page.
pub fn web_validation(error: AppError) -> laravel::Error {
    match error {
        AppError::Validation { field, message } => InvalidInput::new().with(field, message).into(),
        AppError::ValidationFailed { field, message } => InvalidInput::new().with(field, message).into(),
        AppError::InvalidPublication => InvalidInput::new().with("publication", "invalid publication").into(),
        AppError::InvalidVersion => InvalidInput::new()
            .with("expected_updated_at", "Reload the option list before editing.")
            .into(),
        AppError::ParseFailed(message) => InvalidInput::new().with("general", message).into(),
        AppError::InvalidRequest(message) => InvalidInput::new().with("general", message).into(),
        AppError::TemplatesNotSaved => InvalidInput::new()
            .with("general", "Message templates changed elsewhere. Reload before saving.")
            .into(),
        AppError::InvalidBody => InvalidInput::new().with("general", "Failed to parse JSON body").into(),
        AppError::InvalidCalendarRequest => InvalidInput::new().with("general", "Kalender SLA tidak valid.").into(),
        AppError::InvalidCalendar => InvalidInput::new()
            .with("general", "Jadwal kalender SLA tidak valid.")
            .into(),
        AppError::CalendarUnavailable => InvalidInput::new()
            .with("general", "Kalender SLA sementara tidak tersedia.")
            .into(),
        AppError::UnsupportedFormat => InvalidInput::new().with("format", "unsupported export format").into(),
        AppError::ExportDisabled => InvalidInput::new()
            .with("general", "Export is disabled for this published report")
            .into(),
        AppError::ExportQueueFull => InvalidInput::new().with("general", "export queue full").into(),
        AppError::InvalidInvitation(message) => InvalidInput::new().with("general", message).into(),
        AppError::AcceptFailed(message) => InvalidInput::new().with("general", message).into(),
        AppError::InvitationNotPending => InvalidInput::new()
            .with(
                "general",
                "This invitation is no longer pending. Refresh to see the current invitations.",
            )
            .into(),
        AppError::InvitationTokenRequired => InvalidInput::new()
            .with("general", "Invitation token is required")
            .into(),
        AppError::InvalidCredentials => InvalidInput::new()
            .with("old_password", "Current password is incorrect.")
            .into(),
        AppError::InvalidId => InvalidInput::new().with("general", "Invalid identifier.").into(),
        AppError::InvalidInput(message) => InvalidInput::new().with("general", message).into(),
        AppError::InvalidInformationRequest => InvalidInput::new()
            .with("general", "Invalid information request.")
            .into(),
        AppError::InvalidReviewCriterion => InvalidInput::new()
            .with("general", "Unknown or duplicate review criterion.")
            .into(),
        AppError::InvalidPayload => InvalidInput::new().with("general", "Invalid payload.").into(),
        AppError::ReviewConflict => InvalidInput::new().with("general", "review conflict").into(),
        AppError::ReviewFinal => InvalidInput::new()
            .with("general", "Submission review is already final.")
            .into(),
        AppError::ReviewNotOwner => InvalidInput::new()
            .with("general", "Another reviewer owns this submission.")
            .into(),
        AppError::ReviewNotStarted => InvalidInput::new()
            .with("general", "Review has not started for this submission.")
            .into(),
        AppError::StageTagConflict => InvalidInput::new()
            .with("general", "Stage tag catalog changed. Reload before saving.")
            .into(),
        AppError::TagNameInUse => InvalidInput::new()
            .with("general", "Tag name is already in use.")
            .into(),
        AppError::TagInUse => InvalidInput::new().with("general", "Tag is in use.").into(),
        AppError::StageTagNotFound => InvalidInput::new().with("general", "Stage tag not found.").into(),
        AppError::StageTagBadRequest | AppError::InvalidStageTag => {
            InvalidInput::new().with("general", "Invalid stage tag.").into()
        }
        AppError::StageTagsUnavailable => InvalidInput::new()
            .with("general", "Stage tags are temporarily unavailable.")
            .into(),
        AppError::ClarificationCreateFailed => InvalidInput::new()
            .with("general", "The request was not saved. Reload before retrying.")
            .into(),
        AppError::InvalidCursor => InvalidInput::new().with("general", "Invalid discussion cursor.").into(),
        AppError::DiscussionUnavailable => InvalidInput::new()
            .with("general", "Discussion is temporarily unavailable.")
            .into(),
        AppError::DiscussionFailed => InvalidInput::new()
            .with("general", "Discussion operation failed.")
            .into(),
        AppError::DiscussionInvalidAttachments => InvalidInput::new()
            .with("attachment_ids", "Invalid discussion attachments.")
            .into(),
        AppError::DiscussionAttachmentNotFound => InvalidInput::new()
            .with("general", "Discussion attachment not found.")
            .into(),
        AppError::LinkInvalid => InvalidInput::new().with("general", "Invalid discussion link.").into(),
        AppError::CsrfError => InvalidInput::new().with("general", "Invalid CSRF token.").into(),
        AppError::InvalidDelegate => InvalidInput::new()
            .with("general", "Invalid reassignment selection or target.")
            .into(),
        AppError::QueryFailed => InvalidInput::new()
            .with("general", "Unable to load reviewer data.")
            .into(),
        AppError::ReassignFailed => InvalidInput::new()
            .with("general", "Bulk reassignment could not be completed.")
            .into(),
        AppError::SnapshotAccessDenied => InvalidInput::new()
            .with("general", "Only Super Admin can access snapshot history.")
            .into(),
        AppError::SnapshotUnavailable => InvalidInput::new().with("general", "Snapshot is unavailable.").into(),
        AppError::SnapshotFailed => InvalidInput::new()
            .with("general", "Failed to trigger snapshot.")
            .into(),
        AppError::ExportFailed => InvalidInput::new()
            .with("general", "Failed to export workspace snapshot.")
            .into(),
        AppError::InvalidEntity => InvalidInput::new().with("general", "Invalid governance entity.").into(),
        AppError::InvalidForm => InvalidInput::new().with("general", "Invalid governance form.").into(),
        AppError::FileRequired => InvalidInput::new().with("general", "CSV file is required.").into(),
        AppError::FileReadError => InvalidInput::new().with("general", "Failed to read CSV file.").into(),
        AppError::ParseError => InvalidInput::new().with("general", "CSV parse error.").into(),
        AppError::DataRequired => InvalidInput::new()
            .with("general", "Either raw_csv or rows must be provided.")
            .into(),
        AppError::ImportValidationFailed => InvalidInput::new()
            .with("general", "Governance validation failed.")
            .into(),
        AppError::CommitFailed => InvalidInput::new()
            .with("general", "Bulk import could not be committed.")
            .into(),
        AppError::ResetFailed => InvalidInput::new().with("general", "Failed to reset workspace.").into(),
        AppError::PhraseMismatch => InvalidInput::new()
            .with("general", "Confirmation phrase does not match.")
            .into(),
        AppError::RevisionConflict => InvalidInput::new().with("general", "revision conflict").into(),
        AppError::HtmlTooLarge => InvalidInput::new()
            .with("file_name", "Berkas HTML maksimal 500 KB.")
            .into(),
        AppError::TooManyHtmlFields => InvalidInput::new()
            .with("html", "HTML maksimal memiliki 100 field unik.")
            .into(),
        AppError::PrototypePollution => InvalidInput::new()
            .with("html", "Nama field HTML tidak diizinkan.")
            .into(),
        AppError::HtmlValidationFailed => InvalidInput::new().with("html", "HTML tidak boleh kosong.").into(),
        AppError::MicrositeNotFound => InvalidInput::new()
            .with("general", "Published microsite not found.")
            .into(),
        AppError::FeatureDisabled => InvalidInput::new()
            .with("general", "This feature is disabled for this workspace.")
            .into(),
        AppError::DocumentTemplateNotFound => InvalidInput::new()
            .with("general", "document template not found")
            .into(),
        AppError::FormatDisabled => InvalidInput::new().with("general", "format is disabled").into(),
        AppError::LetterNumberRequired => InvalidInput::new().with("general", "letter number is required").into(),
        AppError::LetterNumberInUse => InvalidInput::new()
            .with("general", "letter number is already in use")
            .into(),
        AppError::SignerRequired => InvalidInput::new()
            .with("general", "signer name and title are required")
            .into(),
        AppError::SignatureConfirmRequired => InvalidInput::new()
            .with("general", "confirm the signature image before issuing")
            .into(),
        AppError::SubmissionAnonymized => InvalidInput::new()
            .with("general", "submission has been anonymized")
            .into(),
        AppError::AddNoteFailed => InvalidInput::new().with("note", "Catatan tidak boleh kosong.").into(),
        AppError::SubmissionRejected => InvalidInput::new()
            .with("general", "submission has been rejected")
            .into(),
        AppError::ApprovalRequired => InvalidInput::new()
            .with("general", "submission must be approved before issuing")
            .into(),
        AppError::IssuanceInputsChanged => InvalidInput::new()
            .with("general", "issuance inputs or render changed")
            .into(),
        AppError::ExportTooLarge => InvalidInput::new().with("general", "export too large").into(),
        AppError::FileTooLarge => InvalidInput::new().with("general", "file is too large").into(),
        AppError::UnsupportedFileType => InvalidInput::new().with("general", "unsupported file type").into(),
        AppError::LibraryInvalidSlug => InvalidInput::new()
            .with("slug", "Slug tautan publik tidak valid.")
            .into(),
        AppError::LibrarySlugTaken => InvalidInput::new()
            .with("slug", "Slug tautan publik sudah dipakai.")
            .into(),
        AppError::LibraryDownloadLimit => InvalidInput::new().with("general", "Batas unduhan telah habis.").into(),
        AppError::LibraryLinkExpired => InvalidInput::new()
            .with("general", "Tautan publik sudah kedaluwarsa.")
            .into(),
        AppError::LibraryPasswordRequired => InvalidInput::new()
            .with("password", "Password tautan publik wajib diisi.")
            .into(),
        AppError::LibraryInvalidPassword => InvalidInput::new().with("password", "Password salah.").into(),
        AppError::LibraryDownloadDisabled => InvalidInput::new()
            .with("general", "Unduhan dinonaktifkan untuk tautan ini.")
            .into(),
        AppError::ConfirmationRequired => InvalidInput::new()
            .with("acknowledge", "Confirmation required to delete sample data.")
            .into(),
        AppError::MaintenanceConflict => InvalidInput::new()
            .with("general", "Maintenance changed. Refresh before trying again.")
            .into(),
        AppError::ChannelDeliveryFailed(message) => InvalidInput::new().with("general", message).into(),
        error => error.into(),
    }
}

pub fn render_invalid_input(error: &InvalidInput, request: &Request, status: StatusCode) -> Option<Response> {
    if !request.expects_json() && !is_public_native_path(request) {
        return None;
    }

    let mut field_errors = serde_json::Map::new();
    for (field, messages) in error.errors() {
        if let Some(first) = messages.first() {
            field_errors.insert(field.clone(), serde_json::Value::String(first.clone()));
        }
    }

    let body = serde_json::json!({
        "code": "VALIDATION_ERROR",
        "message": error.to_string(),
        "request_id": request_id(request),
        "field_errors": field_errors,
    });

    Some((status, Json(body)).into_response())
}

pub fn respond_unauthenticated(response: Response, error: &laravel::Error, request: &Request) -> Response {
    if request.expects_json()
        && error.status() == StatusCode::UNAUTHORIZED
        && error.downcast_ref::<AppError>().is_none()
    {
        let body = serde_json::json!({
            "code": "UNAUTHORIZED",
            "message": "Unauthenticated.",
            "request_id": request_id(request),
        });

        return (StatusCode::UNAUTHORIZED, Json(body)).into_response();
    }

    response
}

pub fn render_app_error(error: &AppError, request: &Request, status: StatusCode) -> Option<Response> {
    if !request.expects_json() && !is_public_native_path(request) {
        return None;
    }

    let message = match error {
        AppError::Internal(detail) => {
            let request_id = request_id(request);
            tracing::error!(%request_id, error = %detail, "internal server error");
            "Internal server error.".to_owned()
        }
        AppError::InternalError => "Internal server error.".to_owned(),
        other => other.to_string(),
    };

    let mut body = serde_json::json!({
        "code": error.code(),
        "message": message,
        "request_id": request_id(request),
    });

    let field_error = match error {
        AppError::Validation { field, message } => Some((field.to_string(), message)),
        AppError::ValidationFailed { field, message } => Some((field.clone(), message)),
        AppError::BootstrapValidation { field, message } => Some(((*field).to_owned(), message)),
        _ => None,
    };
    if let Some((field, message)) = field_error {
        let mut errors = serde_json::Map::new();
        errors.insert(field, serde_json::json!(message));
        body["field_errors"] = serde_json::Value::Object(errors);
    }

    if matches!(error, AppError::ClarificationLinkUnavailable) {
        body["saved"] = serde_json::Value::Bool(true);
    }

    if matches!(error, AppError::AuthenticatedReviewRequired) {
        body["decisionChanged"] = serde_json::Value::Bool(false);
    }

    if let AppError::TicketEventMismatch {
        actual_asset_id,
        event_title,
    } = error
    {
        body["actual_asset_id"] = serde_json::Value::String(actual_asset_id.to_string());
        if let Some(title) = event_title {
            body["event_title"] = serde_json::Value::String(title.clone());
        }
    }

    let response = (status, Json(body)).into_response();
    let response = if request.path().starts_with("/api/v1/public/reports/") {
        response.with_header("cache-control", "private, no-store")
    } else {
        response
    };
    if matches!(error, AppError::MaintenanceActive | AppError::MaintenanceUnavailable) {
        return Some(response.with_header("retry-after", "30"));
    }
    if matches!(error, AppError::RateLimited) {
        return Some(response.with_header("retry-after", "60"));
    }
    if matches!(error, AppError::RateLimitUnavailable) {
        return Some(response.with_header("retry-after", "15"));
    }
    Some(response)
}

fn is_public_native_path(request: &Request) -> bool {
    let path = request.path();
    path == "/s" || path.starts_with("/s/") || path == "/r" || path.starts_with("/r/")
}

fn request_id(request: &Request) -> String {
    request
        .header("x-request-id")
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| laravel::str::uuid7().to_string())
}
