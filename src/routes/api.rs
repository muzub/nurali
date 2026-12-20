use laravel::auth::Authenticate;
use laravel::http::middleware::{LimitBody, LimitUploads};
use laravel::prelude::*;
use serde_json::json;

use crate::auth::ApiTokens;
use crate::http::handlers::api::{
    analytics, api_tokens, assets, audit, auth_bootstrap, auth_security, backups, checkin, clarifications, discussion,
    document_issuance, documents, google_auth, governance, html_sandbox, invitations, job_center, library,
    library_public, library_shares, master_data, member_grants, message_templates, microsite_media, microsites,
    notifications, officers, operations, page_html, page_templates, pages, projects, public_links, public_lookup,
    public_map, public_microsites, public_pages, public_reports, readiness, recycle_bin, report_grants, reports,
    response_dashboard, response_presentation, response_query, roles, sample_data, submission_actions,
    submission_files, submissions, tickets, workspace_settings, workspace_users,
};
use crate::services::clarifications as clarification_service;
use crate::services::discussion as discussion_service;

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));
    route.get("/auth/bootstrap", auth_bootstrap::status);
    route.post("/auth/bootstrap", auth_bootstrap::store);
    route.get("/auth/google/status", google_auth::status);
    route.get("/health", operations::health);
    route.get("/public/maintenance", operations::public_maintenance);

    route.middleware(Authenticate::via::<ApiTokens>()).group(|route| {
        route.get("/response-overview", analytics::overview);
        route.post("/auth/change-password", auth_security::change_password);
        route.post("/auth/revoke-sessions", auth_security::revoke_sessions);

        route.get("/projects", projects::index);
        route.post("/projects", projects::store);
        route.get("/projects/{project}", projects::show);
        route.put("/projects/{project}", projects::update);
        route.post("/projects/{project}/archive", projects::archive);
        route.delete("/projects/{project}/archive", projects::unarchive);

        route.get("/workspace/roles", roles::index);
        route.post("/workspace/roles", roles::store);
        route.put("/workspace/roles/{role}", roles::update);
        route.delete("/workspace/roles/{role}", roles::destroy);

        route.get("/workspace/users", workspace_users::index);
        route.post("/workspace/users", workspace_users::store);
        route.patch("/workspace/users/{user}", workspace_users::update);
        route.post("/workspace/users/{user}/password", workspace_users::set_password);

        route.get("/workspace/member-grants", member_grants::index);
        route.post("/workspace/member-grants", member_grants::store);
        route.delete("/workspace/member-grants/{id}", member_grants::destroy);

        route.get("/workspace/invitations", invitations::index);
        route.post("/workspace/invitations", invitations::store);
        route.post("/workspace/invitations/{invitation}/resend", invitations::resend);
        route.delete("/workspace/invitations/{invitation}", invitations::destroy);

        route.get("/workspace/api-tokens", api_tokens::index);
        route.post("/workspace/api-tokens", api_tokens::store);
        route.delete("/workspace/api-tokens/{id}", api_tokens::destroy);

        route.get("/workspace/settings", workspace_settings::show);
        route.patch("/workspace/settings", workspace_settings::update);
        route.get("/settings/ticket-sla-calendar", tickets::ticket_sla_calendar_show);
        route.put("/settings/ticket-sla-calendar", tickets::ticket_sla_calendar_update);
        route.get("/workspace/audit", audit::index);
        route.get("/workspace/backups/export", backups::export);
        route
            .post("/workspace/backups/preview", backups::preview)
            .middleware(LimitBody::megabytes(8));
        route
            .post("/workspace/backups/restore", backups::restore)
            .middleware(LimitBody::megabytes(8));
        route.get("/workspace/sample-data", sample_data::show);
        route.post("/workspace/sample-data/generate", sample_data::generate);
        route.post("/workspace/sample-data/delete", sample_data::destroy);
        route.get("/workspace/sample-responses/stats", sample_data::sample_responses_stats);
        route.post("/workspace/sample-responses/purge", sample_data::purge_sample_responses);
        route.get("/workspace/features", workspace_settings::features);
        route.patch("/workspace/features/{key}", workspace_settings::update_feature);
        route.get("/workspace/message-templates", message_templates::index);
        route.put("/workspace/message-templates", message_templates::update);
        route.get(
            "/workspace/notification-settings",
            notifications::notification_settings_show,
        );
        route.put(
            "/workspace/notification-settings",
            notifications::notification_settings_update,
        );
        route.get("/workspace/email-outbox", notifications::index);
        route.post("/workspace/email-outbox/test", notifications::send_test_email);
        route.post("/workspace/notification-channels/test", notifications::test_channel);

        route.get("/system-health", operations::system_health);
        route.get("/maintenance", operations::maintenance);
        route.post("/maintenance/{action}", operations::maintenance_action);

        route.get("/operation-jobs", job_center::index);
        route.get("/operation-jobs/{kind}/{id}", job_center::show);
        route.post("/operation-jobs/{kind}/{id}/{action}", job_center::action);

        route.get("/workspace/document-settings", documents::settings_show);
        route.put("/workspace/document-settings", documents::settings_update);
        route.get("/document-templates", documents::index);
        route.post("/document-templates/preview-docx", documents::preview_docx);
        route.post("/document-templates", documents::store);
        route.get("/document-templates/{id}", documents::show);
        route.put("/document-templates/{id}", documents::update);
        route.delete("/document-templates/{id}", documents::destroy);

        route.post("/assets/validate-html", html_sandbox::validate_html);
        route.get("/assets", assets::index);
        route.post("/assets", assets::store);
        route.get("/assets/{asset}", assets::show);
        route.delete("/assets/{asset}", recycle_bin::delete_asset);
        route.put("/assets/{asset}/draft", assets::update_draft);
        route.post("/assets/{asset}/publish", assets::publish);
        route.post("/assets/{asset}/deactivate", assets::deactivate);
        route.get("/assets/{asset}/analytics", assets::analytics);
        route
            .post("/assets/{asset}/media", microsite_media::upload)
            .middleware(LimitUploads::bytes(
                crate::services::microsite_media::UPLOAD_REQUEST_LIMIT_BYTES,
            ));
        route.get("/assets/{asset}/media/{media}", microsite_media::show);
        route.delete("/assets/{asset}/media/{media}", microsite_media::destroy);
        route.get(
            "/assets/{asset}/response-analytics/presentation",
            response_presentation::show,
        );
        route.put(
            "/assets/{asset}/response-analytics/presentation",
            response_presentation::update,
        );
        route.post(
            "/assets/{asset}/response-analytics/dashboard-query",
            response_dashboard::query,
        );
        route.post("/assets/{asset}/response-analytics/query", response_query::query);
        route.post("/assets/{asset}/readiness", readiness::check);
        route.get("/assets/{asset}/qr", assets::qr);

        route.get("/page-templates", page_templates::index);
        route.post("/pages/{page}/template", page_templates::apply);
        route
            .post("/pages/{page}/html", page_html::store)
            .middleware(LimitBody::megabytes(2));
        route.post("/pages/{page}/html/activate", page_html::activate);
        route.delete("/pages/{page}/html", page_html::destroy);
        route.get("/pages", pages::index);
        route.post("/pages", pages::store);
        route.get("/pages/{page}", pages::show);
        route.delete("/pages/{page}", recycle_bin::delete_page);
        route.put("/pages/{page}/draft", pages::update_draft);
        route.post("/pages/{page}/publish", pages::publish);
        route.post("/pages/{page}/deactivate", pages::deactivate);

        route.get("/microsites", microsites::index);
        route.post("/microsites", microsites::store);
        route.get("/microsites/{microsite}", microsites::show);
        route.put("/microsites/{microsite}/draft", microsites::update_draft);
        route.post("/microsites/{microsite}/publish", microsites::publish);
        route.post("/microsites/{microsite}/deactivate", microsites::deactivate);

        route.get("/assets/{asset}/eligible-assignees", officers::eligible_assignees_asset);
        route.get("/submissions/eligible-assignees", officers::eligible_assignees);
        route.post("/submissions/reassign", officers::reassign);
        route.get("/officers/kpi", officers::kpi);
        route.post("/assets/{asset}/submissions/{submission}/claim", officers::claim);
        route.get("/governance/samples/{entity}", governance::sample_csv);
        route
            .post("/governance/staging/preview", governance::staging_preview)
            .middleware(LimitBody::megabytes(16));
        route.post("/governance/staging/commit", governance::staging_commit);
        route.post("/governance/factory-reset", governance::factory_reset);
        route.get("/governance/snapshots/status", governance::snapshots_status);
        route.post("/governance/snapshots/trigger", governance::trigger_snapshot);
        route.get("/governance/snapshots/{id}/download", governance::download_snapshot);
        route.get("/governance/snapshots/export-sql", governance::export_sql);
        route.get("/governance/snapshots/export-json", governance::export_json);
        route.get("/assets/{asset}/submissions/export", reports::export_submissions);
        route.get("/assets/{asset}/submissions", submissions::index);
        route.get("/assets/{asset}/submissions/{submission}", submissions::show);
        route.patch(
            "/assets/{asset}/submissions/{submission}/status",
            submissions::update_status,
        );
        route.post(
            "/assets/{asset}/submissions/{submission}/anonymize",
            submissions::anonymize,
        );
        route.post("/assets/{asset}/submissions/{submission}/notes", submissions::add_note);
        route.get(
            "/assets/{asset}/submissions/{submission}/clarifications",
            clarifications::list,
        );
        route.post(
            "/assets/{asset}/submissions/{submission}/clarifications",
            clarifications::store,
        );
        route.get(
            "/assets/{asset}/submissions/{submission}/clarifications/files/{file}",
            clarifications::download_file,
        );
        route.get("/workspace/pages-responses/access", discussion::workspace_access);
        route.get("/assets/{asset}/access", discussion::page_access);
        route.get(
            "/assets/{asset}/submissions/{submission}/access",
            discussion::response_access,
        );
        route.get(
            "/assets/{asset}/submissions/{submission}/discussion",
            discussion::thread,
        );
        route.post(
            "/assets/{asset}/submissions/{submission}/discussion/actions",
            discussion::action,
        );
        route
            .post(
                "/assets/{asset}/submissions/{submission}/discussion/attachments",
                discussion::upload_attachment,
            )
            .middleware(LimitUploads::bytes(
                discussion_service::DISCUSSION_ATTACHMENT_REQUEST_LIMIT_BYTES,
            ));
        route.get(
            "/assets/{asset}/submissions/{submission}/discussion/attachments/{file}",
            discussion::download_attachment,
        );
        route.post(
            "/assets/{asset}/submissions/{submission}/discussion/read",
            discussion::mark_read,
        );
        route.post(
            "/assets/{asset}/submissions/{submission}/whatsapp-intent",
            discussion::whatsapp_intent,
        );
        route.post(
            "/assets/{asset}/submissions/{submission}/discussion/links",
            discussion::issue_link,
        );
        route.get(
            "/assets/{asset}/submissions/{submission}/documents",
            document_issuance::index,
        );
        route.post(
            "/assets/{asset}/submissions/{submission}/documents",
            document_issuance::store,
        );
        route.post(
            "/assets/{asset}/submissions/{submission}/ticket/revoke",
            checkin::revoke_ticket,
        );
        route.post(
            "/assets/{asset}/submissions/{submission}/checkin",
            checkin::check_in_submission,
        );
        route.post("/assets/{asset}/tickets/checkin", checkin::check_in_ticket);

        route.get("/files/{file}", submission_files::download);
        route.post("/files/{file}/signed-token", submission_files::signed_token);

        route.post("/assets/{asset}/exports", reports::create_export_job);
        route.get("/assets/{asset}/exports", reports::index);
        route.get("/assets/{asset}/exports/{job}", reports::show);
        route.get("/exports/download/{token}", reports::download);

        route.post("/assets/{asset}/reports/grants", report_grants::create);
        route.delete("/assets/{asset}/reports/grants/{grant_id}", report_grants::revoke);

        route.get("/assets/{asset}/stage-tags", tickets::stage_tags_list);
        route.post("/assets/{asset}/stage-tags", tickets::stage_tag_store);
        route.get("/assets/{asset}/stage-tags/{tag_id}", tickets::stage_tag_show);
        route.patch("/assets/{asset}/stage-tags/{tag_id}", tickets::stage_tag_update);
        route.delete("/assets/{asset}/stage-tags/{tag_id}", tickets::stage_tag_destroy);

        route.get("/datasets", master_data::index);
        route.get("/datasets/page-links", master_data::page_links);
        route
            .post("/datasets", master_data::store)
            .middleware(LimitBody::megabytes(16));
        route
            .post("/datasets/preview", master_data::preview)
            .middleware(LimitBody::megabytes(8));
        route.get("/datasets/{dataset}", master_data::show);
        route
            .put("/datasets/{dataset}", master_data::update)
            .middleware(LimitBody::megabytes(16));
        route.delete("/datasets/{dataset}", master_data::destroy);
        route.get("/datasets/{dataset}/lookup", master_data::lookup);

        route.get("/option-lists", master_data::option_lists);
        route.post("/option-lists", master_data::store_option_list);
        route.put("/option-lists/{option_list}", master_data::update_option_list);
        route.put(
            "/option-lists/{option_list}/publication",
            master_data::publish_option_list,
        );
        route.delete("/option-lists/{option_list}", master_data::destroy_option_list);

        route.get("/library-assets", library::index);
        route
            .post("/library-assets", library::store)
            .middleware(LimitBody::megabytes(12));
        route.get("/library-assets/{id}", library::show);
        route.get("/library-assets/{id}/download", library::download);
        route.delete("/library-assets/{id}", library::destroy);
        route
            .patch("/library-assets/{id}", library_shares::update_asset)
            .middleware(LimitBody::megabytes(1));
        route.get("/library-assets/{id}/shares", library_shares::shares_index);
        route
            .put("/library-assets/{id}/shares", library_shares::shares_replace)
            .middleware(LimitBody::megabytes(1));
        route.post("/library-assets/{id}/transfer", library_shares::transfer);
        route.get("/library-assets/{id}/share-access", library_shares::share_access);

        route.get("/trash", recycle_bin::trash_index);
        route.put("/trash/policy", recycle_bin::trash_policy);
        route.post("/trash/{id}/{action}", recycle_bin::trash_action);

        route.get("/governance/recycle-bin", recycle_bin::governance_index);
        route.post(
            "/governance/recycle-bin/{module}/{id}/restore",
            recycle_bin::governance_restore,
        );
        route.post(
            "/governance/recycle-bin/{module}/{id}/purge",
            recycle_bin::governance_purge,
        );
    });

    route.get("/public/links/{slug}", public_links::show);
    route.post("/public/links/{slug}/unlock", public_links::unlock);
    route.post("/public/links/{slug}/resolve", public_links::resolve);
    route.get("/public/qr/{slug}", public_links::qr);

    route.get("/public/resolve-map", public_map::resolve);
    route.get("/public/files/signed/{token}", submission_files::signed_download);

    route.get("/public/library/{slug}", library_public::meta);
    route.post("/public/library/{slug}/unlock", library_public::unlock);
    route.get("/public/library/{slug}/content", library_public::content);
    route.get("/public/library/{slug}/thumb", library_public::thumb);
    route.get("/public/pages/{slug}", public_pages::show);
    route.get("/public/pages/{slug}/html", public_pages::html);
    route.post("/public/pages/{slug}/unlock", public_pages::unlock);
    route.post("/public/pages/{slug}/submit", public_pages::submit);
    route
        .post("/public/pages/{slug}/upload", submission_files::upload_public)
        .middleware(LimitUploads::bytes(
            crate::services::submission_files::UPLOAD_REQUEST_LIMIT_BYTES,
        ));
    route
        .get("/public/pages/{slug}/lookup", public_lookup::show)
        .middleware(Authenticate::via::<ApiTokens>().optional());
    route
        .post("/public/pages/{slug}/lookup", public_lookup::lookup)
        .middleware(Authenticate::via::<ApiTokens>().optional());
    route.post("/public/pages/{slug}/lookup/otp", public_lookup::otp_start);
    route.post("/public/pages/{slug}/lookup/verify", public_lookup::otp_verify);
    route.post("/public/pages/{slug}/track", tickets::public_track);
    route.post("/public/pages/{slug}/track/recover", tickets::public_track_recover);
    route.post("/public/discussion-access/exchange", discussion::public_exchange);
    route.get("/public/discussion-access/context", discussion::public_context);
    route.get("/public/discussion-access/access", discussion::public_access);
    route.post("/public/discussion-access/actions", discussion::public_action);
    route
        .post(
            "/public/discussion-access/attachments",
            discussion::public_upload_attachment,
        )
        .middleware(LimitUploads::bytes(
            discussion_service::DISCUSSION_ATTACHMENT_REQUEST_LIMIT_BYTES,
        ));
    route.get("/public/discussion-access/files/{file}", discussion::public_file);
    route.post("/public/discussion-access/logout", discussion::public_logout);
    route.get("/public/actions", submission_actions::preview_missing);
    route.get("/public/actions/{token}", submission_actions::preview);
    route.post("/public/actions", submission_actions::execute_missing);
    route.post("/public/actions/{token}", submission_actions::execute);
    route.post("/public/actions/{token}/execute", submission_actions::execute);
    route.get("/public/clarifications/{token}", clarifications::public_detail);
    route.post("/public/clarifications/{token}/view", clarifications::public_view);
    route
        .post("/public/clarifications/{token}/upload", clarifications::public_upload)
        .middleware(LimitUploads::bytes(
            clarification_service::CLARIFICATION_UPLOAD_REQUEST_LIMIT_BYTES,
        ));
    route.post("/public/clarifications/{token}/reply", clarifications::public_reply);
    route.get(
        "/public/clarifications/{token}/files/{file_id}",
        clarifications::public_file,
    );
    route.get("/public/pages/{slug}/receipts/{receipt}", checkin::public_receipt);
    route.get("/public/pages/{slug}/tickets/{token}", checkin::public_ticket);

    route.get("/public/microsites/{slug}", public_microsites::show);
    route.get("/public/microsites/{slug}/media/{media}", microsite_media::public_show);
    route.post("/public/microsites/{slug}/unlock", public_microsites::unlock);
    route.post(
        "/public/microsites/{slug}/blocks/{block_id}/unlock",
        public_microsites::unlock_block,
    );
    route.get(
        "/public/microsites/{slug}/visitor-count",
        public_microsites::visitor_count,
    );
    route.post("/public/microsites/{slug}/clicks", public_microsites::click);

    route.get("/public/reports/{slug}/meta", public_reports::meta);
    route.get("/public/reports/{slug}", public_reports::show);
    route.post("/public/reports/{slug}/unlock", public_reports::unlock);
    route.post("/public/reports/{slug}/export", public_reports::export);

    route.get("/public/invitations/{token}", invitations::public_show);
    route.post("/public/invitations/{token}/accept", invitations::public_accept);
}
