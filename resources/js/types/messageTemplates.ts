// Mirrors the message template DTOs in `src/dto/` (backend).
export interface MessageTemplate {
    id: string;
    group: string;
    name: string;
    subject: string;
    body: string;
}

export interface MessageTemplateGroup {
    id: string;
    label: string;
    channel: string;
    selectable: boolean;
    variables: string[];
    required: string[];
}

export interface MessageTemplatesDocument {
    revision: number;
    groups: MessageTemplateGroup[];
    templates: MessageTemplate[];
}
