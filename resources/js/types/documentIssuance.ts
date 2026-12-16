// Mirrors the Document Issuance DTOs in `src/dto/` (backend).
import type { DocumentBlock, DocumentSettings, DocumentTemplate } from './documents';

export interface IssuedDocument {
    id: string;
    workspace_id: string;
    asset_id: string;
    submission_id: string;
    document_template_id?: string | null;
    template_name: string;
    letter_number: string;
    letter_date: string;
    issue_city: string;
    signer_name: string;
    signer_nip: string;
    signer_title: string;
    format: string;
    issued_by?: string | null;
    issued_by_name: string;
    issued_at: string;
    metadata?: Record<string, unknown>;
}

export interface SubmissionDocumentsView {
    templates: DocumentTemplate[];
    issued_documents: IssuedDocument[];
    recommended_template_id?: string | null;
    matched_rule_summary?: string | null;
    suggested_letter_number?: string | null;
    settings: DocumentSettings;
    blocked_reason?: string | null;
    blocked_message?: string | null;
    include_sensitive: boolean;
}

export interface IssueDocumentRequest {
    verified_rows?: string[][];
    expected_settings_revision?: number | null;
    template_id?: string | null;
    template?: Record<string, unknown> | null;
    format: string;
    record_issuance: boolean;
    issue_key?: string | null;
    auto_letter_number?: boolean;
    letter_number?: string;
    letter_date?: string;
    issue_city?: string;
    signer_name?: string;
    signer_nip?: string;
    signer_title?: string;
    confirm_signature_image?: boolean;
}

export interface IssueResponse {
    settings_revision: number;
    record?: IssuedDocument | null;
    template: DocumentTemplate;
    rendered_blocks: DocumentBlock[];
    variables: Record<string, string>;
    footer_text?: string | null;
    matched_auto: boolean;
}
