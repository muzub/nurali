// Mirrors the check-in, public verification, and ticket DTOs in `src/dto/` (backend).

export interface CheckinEvent {
    asset_id: string;
    title: string;
    slug: string;
    project_id?: string | null;
}

export type PublicVerificationKind = 'receipt' | 'ticket';

// `PublicReceiptVerification` and `PublicTicketVerification` share the same shape.
export interface PublicReceiptVerification {
    status_label: string;
    status_category: string;
    receipt_number: string;
    asset_title: string;
    slug: string;
    version: number;
    status: string;
    submitted_at: string;
}

export type PublicTicketVerification = PublicReceiptVerification;

export interface CheckinIndexProps {
    events: CheckinEvent[];
    can_checkin: boolean;
    initial_asset_id?: string | null;
    [key: string]: unknown;
}

export interface CheckinRequest {
    asset_id: string;
    reference: string;
    pin: string;
}
