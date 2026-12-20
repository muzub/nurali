// Mirrors the page, public page, and response DTOs in `src/dto/` (backend).
import type { Dataset } from './masterData';
import type { Project } from './project';

export interface PageAsset {
    id: string;
    workspace_id: string;
    project_id?: string | null;
    owner_id: string;
    type: string;
    title: string;
    description: string;
    slug: string;
    status: 'Draft' | 'Published' | 'Inactive';
    color: string;
    revision: number;
    clicks: number;
    views: number;
    created_at: string;
    updated_at: string;
}

export interface Choice {
    id: string;
    label: string;
}

export interface PageField {
    id: string;
    type: string;
    label: string;
    required: boolean;
    description: string;
    placeholder: string;
    options: Choice[];
    sensitive: boolean;
    default_value: string;
    /** Optional master-data lookup binding (mirrors `FieldDto` di backend). */
    master_id?: string | null;
    master_version?: number | null;
    key_column?: string;
    lookup_field?: string;
    lookup_column?: string;
}

export interface SharedReportSettings {
    enabled: boolean;
    id_scoped: boolean;
    protected: boolean;
    password_set: boolean;
    start_at?: string | null;
    end_at?: string | null;
    visible_fields: string[];
    allow_export: boolean;
}

export interface SharedReportSettingsInput {
    enabled: boolean;
    id_scoped: boolean;
    protected: boolean;
    password?: string;
    start_at?: string | null;
    end_at?: string | null;
    visible_fields: string[];
    allow_export: boolean;
}

export interface PageOfficer {
    id: string;
    user_id?: string | null;
    email: string;
    name?: string | null;
    role?: string | null;
    start_time: string;
    end_time: string;
    days: string[];
    notes?: string | null;
    active: boolean;
}

export interface ReviewCriterion {
    id: string;
    label: string;
    field_ids?: string[];
    allow_not_applicable?: boolean;
}

export type ReviewCheckResult = 'verified' | 'unverified' | 'not_applicable' | 'invalid' | 'needs_information';

export interface ReviewCheck {
    criterion_id: string;
    result: string;
    evidence: string[];
    note: string;
    checked_by?: string;
    checked_at?: string;
    evidence_revision?: number;
    invalidated?: boolean;
}

export interface ReviewEvidenceOption {
    id: string;
    label: string;
    field_id?: string;
    criterion_ids?: string[];
}

export interface ReviewState {
    required_evidence: Record<string, string>;
    revision: number;
    data_revision: number;
    stage: string;
    status: string;
    owner_id: string;
    owner_name: string;
    owner_email?: string | null;
    checks: ReviewCheck[];
    criteria: ReviewCriterion[];
    evidence: ReviewEvidenceOption[];
    blocking_requests: number;
    reason: string;
    can_take_over: boolean;
    can_delegate: boolean;
    checked_in: boolean;
    can_act: boolean;
    current_actor_id: string;
    can_notify_applicant: boolean;
    identity_source: string;
}

export interface HtmlFieldInfo {
    id: string;
    name: string;
    type: string;
    required: boolean;
    sensitive: boolean;
}

export interface PublicPageHtml {
    file_name: string;
    source: string;
    fields: HtmlFieldInfo[];
    collect: boolean;
}

export interface PageSettings {
    locale: string;
    collect_responses: boolean;
    allow_manual: boolean;
    receipt: boolean;
    approval: boolean;
    protected: boolean;
    password_set: boolean;
    checkin_pin_set: boolean;
    pin_expires?: string | null;
    start_at?: string | null;
    end_at?: string | null;
    unique_key: boolean;
    unique_field_id?: string | null;
    ticket: boolean;
    show_tracking_stages: boolean;
    result_mode: string;
    enable_quick_actions?: boolean;
    require_ui_sign_in: boolean;
    google_allowed_domains?: string | null;
    officers?: PageOfficer[];
    notify_officers?: boolean;
    notify_only_on_duty?: boolean;
    assignment_mode?: string;
    enable_sla_tracking?: boolean;
    sla_hours?: number;
    escalate_to_email?: string | null;
    escalation_timeout_hours?: number;
    shared_report: SharedReportSettings;
    review_criteria?: ReviewCriterion[];
    html_collect?: boolean;
    html_file_name?: string | null;
    html_source?: string | null;
    html_fields?: HtmlFieldInfo[];
}

export interface PageDraft {
    asset_id: string;
    fields: PageField[];
    settings: PageSettings;
    revision: number;
    updated_by?: string | null;
    updated_at: string;
}

export interface PageDetail {
    asset: PageAsset;
    draft: PageDraft;
}

export interface PageTemplateSettings {
    collect_responses: boolean;
    receipt: boolean;
    approval: boolean;
    ticket: boolean;
    show_tracking_stages: boolean;
    enable_sla_tracking: boolean;
    sla_hours: number;
    review_criteria?: ReviewCriterion[];
}

export interface PageTemplate {
    id: string;
    title: string;
    short_title: string;
    description: string;
    category: string;
    color: string;
    icon: string;
    badge?: string | null;
    highlights: string[];
    fields: PageField[];
    settings: PageTemplateSettings;
}

export interface PageAbilities {
    create: boolean;
    edit: boolean;
    publish: boolean;
}

export interface ReadinessIssue {
    code: string;
    severity: string;
    message: string;
    field_id?: string | null;
    block_id?: string | null;
    resource_type?: string | null;
    resource_id?: string | null;
    fix_target: string;
}

export interface ReadinessReport {
    revision: number;
    status: string;
    fingerprint: string;
    checked_at: string;
    issues: ReadinessIssue[];
}

export interface StageTag {
    id: string;
    name: string;
    color: string;
    position: number;
    active: boolean;
    require_note: boolean;
    pause_sla: boolean;
    in_use?: number | null;
}

export interface StageTagCatalog {
    revision: number;
    tags: StageTag[];
}

export interface ClarificationFile {
    file_id: string;
    original_filename: string;
    file_size: number;
    mime_type: string;
    preview_url: string;
}

export interface StaffClarification {
    criterion_ids?: string[];
    id: string;
    submission_id: string;
    workspace_id: string;
    asset_id: string;
    recipient_phone: string;
    recipient_name: string;
    officer_user_id?: string | null;
    officer_name: string;
    officer_message: string;
    reply_text: string;
    reply_file_ids: string[];
    status: string;
    expires_at: string;
    submitted_at?: string | null;
    created_at: string;
    viewed_at?: string | null;
    files?: ClarificationFile[];
}

export interface PublicReply {
    id: string;
    status: string;
    form_title: string;
    page_slug: string;
    receipt_number: string;
    recipient_name: string;
    recipient_phone: string;
    officer_name: string;
    officer_message: string;
    created_at: string;
    expires_at: string;
    submitted_at?: string | null;
    reply_text: string;
    files: ClarificationFile[];
    officer_phone: string;
}

export interface ClarificationTemplate {
    id: string;
    group: string;
    name: string;
    subject: string;
    body: string;
}

export interface PublicClarification extends PublicReply {
    is_new: boolean;
    guidance_files?: ClarificationFile[] | null;
    confirmation_template?: ClarificationTemplate | null;
}

export interface DiscussionMention {
    user_id?: string;
    officer_id?: string;
    name: string;
}

export interface DiscussionAttachment {
    id: string;
    name: string;
    size: number;
    mimeType: string;
}

export interface DiscussionMessage {
    id: string;
    submissionId: string;
    authorName: string;
    roleLabel?: string | null;
    kind?: string | null;
    body: string;
    mentions?: DiscussionMention[] | null;
    attachments?: DiscussionAttachment[] | null;
    metadata?: Record<string, unknown> | null;
    createdAt: string;
}

export interface DiscussionCapabilities {
    canViewAnswers: boolean;
    canReadThread: boolean;
    canSendMessage: boolean;
    canChangeStatus: boolean;
    canViewSensitive: boolean;
}

export interface AccessCapabilities {
    view_answers: boolean;
    send_message: boolean;
    change_status: boolean;
}

export interface AccessActor {
    display_name: string;
    role_label: string;
    kind: string;
    source: string;
    access_state: string;
    capabilities: AccessCapabilities;
    page_count?: number | null;
}

export interface AccessList {
    scope: string;
    total: number;
    actors: AccessActor[];
    next_cursor: string | null;
}

export interface DiscussionThread {
    messageTemplates: ClarificationTemplate[];
    messages: DiscussionMessage[];
    capabilities: DiscussionCapabilities;
    status: string;
    receipt: string;
    pageTitle: string;
    assignedOfficerId?: string | null;
    assignedOfficerName?: string | null;
    unreadCount: number;
    nextBefore: string | null;
}

export interface PublicActionPreview {
    valid: boolean;
    already_used: boolean;
    action: string;
    target_status: string;
    current_status: string;
    receipt_number: string;
    submission_id: string;
    asset_id: string;
    officer: string;
    expires_at: number;
}

export interface PublicDiscussionAnswer {
    field_id: string;
    label: string;
    type: string;
    value: unknown;
}

export interface PublicDiscussionCapabilities {
    can_view_answers: boolean;
    can_read_thread: boolean;
    can_send_message: boolean;
    can_change_status: boolean;
    can_view_sensitive: boolean;
}

export interface PublicDiscussionContext {
    reply_templates: ClarificationTemplate[];
    page: { title: string; receipt: string };
    response: { status: string; answers: PublicDiscussionAnswer[] };
    viewer: { name: string; role_label: string; is_external: boolean };
    capabilities: PublicDiscussionCapabilities;
    csrf_token: string;
    messages: DiscussionMessage[];
    next_before: string | null;
}

export interface PublicDiscussionExchangeResponse {
    success: boolean;
    csrf_token: string;
    expiresAt: string;
}

export interface PublicDiscussionActionResponse {
    message?: DiscussionMessage | null;
    status?: string | null;
    statusChanged: boolean;
    notifiedCount?: number | null;
    messages: DiscussionMessage[];
}

export interface PublicDiscussionLogoutResponse {
    success: boolean;
    cookieExpired: boolean;
}

export interface PagesIndexProps {
    pages: PageAsset[];
    selected: PageDetail | null;
    projects: Project[];
    abilities: PageAbilities;
    datasets?: Dataset[];
    stage_tags?: StageTagCatalog | null;
    can_manage_stage_tags?: boolean;
    page_templates?: PageTemplate[];
    [key: string]: unknown;
}

export interface SubmissionAnswer {
    field_id: string;
    type: string;
    label: string;
    value: unknown;
    pin_protected?: boolean;
    sensitive?: boolean;
}

export interface TicketSla {
    target_hours: number;
    elapsed_minutes: number;
    mode: string;
    status: string;
    due_at?: string | null;
}

export interface Submission {
    id: string;
    asset_id: string;
    workspace_id: string;
    project_id: string;
    version: number;
    status: string;
    review_stage: string;
    review_revision: number;
    review_reason?: string;
    receipt_number: string;
    idempotency_key?: string;
    unique_key_value?: string;
    answers: Record<string, SubmissionAnswer>;
    client_ip: string;
    user_agent: string;
    assigned_officer_id?: string;
    assigned_officer_name?: string;
    assigned_officer_email?: string;
    sla_status?: string;
    sla_elapsed_minutes?: number;
    sla_remaining_minutes?: number;
    sla_due_at?: string | null;
    sla_should_escalate?: boolean;
    ticket_sla?: TicketSla | null;
    is_sample: boolean;
    has_ticket: boolean;
    checked_in_at?: string | null;
    ticket_revoked_at?: string | null;
    created_at: string;
    updated_at: string;
}

export interface SubmissionPagination {
    page: number;
    limit: number;
    total: number;
    total_pages: number;
}

export interface SubmissionNote {
    id: string;
    submission_id: string;
    author_id?: string | null;
    author_name: string;
    note: string;
    audience?: string;
    created_at: string;
}

export interface ResponseAbilities {
    review: boolean;
    decide: boolean;
}

export interface ResponsesIndexProps {
    pages: PageAsset[];
    selected_page_id: string | null;
    submissions: Submission[];
    pagination: SubmissionPagination;
    selected: Submission | null;
    abilities: ResponseAbilities;
    clarifications?: StaffClarification[];
    clarification_stage_tags?: StageTag[];
    clarification_can_create?: boolean;
    discussion?: DiscussionThread | null;
    discussion_mentions?: DiscussionMention[];
    notes?: SubmissionNote[] | null;
    review_state?: ReviewState | null;
    [key: string]: unknown;
}

export interface PublicPageSettings {
    locale: string;
    collect_responses: boolean;
    allow_manual: boolean;
    receipt: boolean;
    approval: boolean;
    protected: boolean;
    password_set: boolean;
    start_at?: string | null;
    end_at?: string | null;
    unique_key: boolean;
    unique_field_id?: string | null;
    ticket: boolean;
    show_tracking_stages: boolean;
    result_mode: string;
}

export interface PublicPage {
    asset_id: string;
    type: string;
    title: string;
    description: string;
    slug: string;
    version: number;
    color: string;
    locked: boolean;
    fields?: PageField[] | null;
    html?: PublicPageHtml | null;
    settings: PublicPageSettings;
    require_ui_sign_in?: boolean;
    visitor_signed_in?: boolean;
    visitor_email?: string | null;
    visitor_sign_in_configured?: boolean;
}
