pub const PERM_CREATE: &str = "create";
pub const PERM_EDIT: &str = "edit";
pub const PERM_PUBLISH: &str = "publish";
pub const PERM_DELETE_OWN: &str = "deleteOwn";
pub const PERM_DELETE_OTHERS: &str = "deleteOthers";
pub const PERM_RESPONSES: &str = "responses";
pub const PERM_EXPORT: &str = "export";
pub const PERM_APPROVE: &str = "approve";
pub const PERM_MASTER: &str = "master";
pub const PERM_USERS: &str = "users";
pub const PERM_SETTINGS: &str = "settings";
pub const PERM_FEATURES: &str = "features";
pub const PERM_SENSITIVE: &str = "sensitive";
pub const PERM_CHECKIN: &str = "checkin";

pub const PERMISSION_CATALOG: &[(&str, &str)] = &[
    (PERM_CREATE, "Create"),
    (PERM_EDIT, "Edit"),
    (PERM_PUBLISH, "Publish"),
    (PERM_DELETE_OWN, "Delete own"),
    (PERM_DELETE_OTHERS, "Delete others"),
    (PERM_RESPONSES, "Responses"),
    (PERM_EXPORT, "Export"),
    (PERM_APPROVE, "Approve"),
    (PERM_MASTER, "Master data"),
    (PERM_USERS, "Users"),
    (PERM_SETTINGS, "Settings"),
    (PERM_FEATURES, "Features"),
    (PERM_SENSITIVE, "Sensitive data"),
    (PERM_CHECKIN, "Check-in"),
];

pub fn canonical_permission(input: &str) -> Option<&'static str> {
    let candidate = input.trim();

    PERMISSION_CATALOG
        .iter()
        .find(|(id, _)| candidate.eq_ignore_ascii_case(id))
        .map(|(id, _)| *id)
}
