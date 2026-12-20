use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::{LimitBody, LimitUploads};
use laravel::prelude::*;

use crate::http::handlers::{
    analytics, auth, backups, checkin, dashboard, document_issuance, documents, google_auth, governance, invitations,
    library, links, master_data, microsite_media, microsites, officers, operations, pages, people_users,
    project_archives, projects, public_microsites, public_pages, recycle_bin, reports, responses, roles, settings,
    shared_reports_public, visitor_auth,
};
use crate::services::discussion as discussion_service;

pub fn routes(route: &mut Router) {
    route.redirect("/", "/projects");

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/login", auth::show_login);
        route.post("/login", auth::login);
        route.get("/auth/google/redirect", google_auth::redirect);
        route.get("/auth/google/callback", google_auth::callback);
        route.get("/forgot-password", auth::show_forgot_password);
        route.post("/forgot-password", auth::send_reset_link);
        route.get("/reset-password/{token}", auth::show_reset_password);
        route.post("/reset-password", auth::reset_password);
    });

    route.middleware(Authenticate).group(|route| {
        route.post("/logout", auth::logout);

        route.get("/projects", projects::index);
        route.post("/projects", projects::store);
        route.put("/projects/{project}", projects::update);
        route.post("/projects/{project}/archive", project_archives::store);
        route.delete("/projects/{project}/archive", project_archives::destroy);

        route.get("/people/roles", roles::index);
        route.post("/people/roles", roles::store);
        route.put("/people/roles/{role}", roles::update);
        route.delete("/people/roles/{role}", roles::destroy);

        route.get("/people/users", people_users::index);
        route.post("/people/users", people_users::store);
        route.patch("/people/users/{user}", people_users::update);

        route.get("/people/invitations", invitations::index);
        route.post("/people/invitations", invitations::store);
        route.post("/people/invitations/{invitation}/resend", invitations::resend);
        route.delete("/people/invitations/{invitation}", invitations::destroy);

        route.get("/settings", settings::index);
        route.get("/settings/message-templates", settings::message_templates_tab);
        route.get("/settings/documents", settings::documents_tab);
        route.get("/settings/document-studio", settings::documents_tab);
        route.get("/settings/api-tokens", settings::api_tokens_tab);
        route.get("/settings/api_tokens", settings::api_tokens_tab);
        route.get("/settings/sample-data", settings::sample_data_tab);
        route.get("/settings/sample_data", settings::sample_data_tab);
        route.post("/settings/sample-data/generate", settings::generate_sample_data);
        route.post("/settings/sample-data/delete", settings::delete_sample_data);
        route.get("/settings/backup/export", backups::export);
        route
            .post("/settings/backup/restore", backups::restore)
            .middleware(LimitBody::megabytes(8));
        route.post("/settings/email/test", settings::send_test_email);
        route.put("/settings/ticket-sla-calendar", settings::update_ticket_sla_calendar);
        route.post("/settings/email/notifications", settings::update_notification_settings);
        route.post("/settings/email/channels/test", settings::test_notification_channel);
        route.post("/settings/maintenance/enter", settings::enter_maintenance);
        route.post("/settings/maintenance/exit", settings::exit_maintenance);
        route.get("/settings/{tab}", settings::tab);
        route.patch("/settings", settings::update);
        route.patch("/settings/features/{key}", settings::update_feature);
        route.put("/settings/message-templates", settings::update_message_templates);
        route.put("/settings/documents", settings::update_document_settings);
        route.post("/settings/api-tokens", settings::create_api_token);
        route.delete("/settings/api-tokens/{id}", settings::revoke_api_token);
        route.post("/settings/security/password", settings::change_password);
        route.post("/settings/security/revoke-sessions", settings::revoke_sessions);

        route.get("/documents", documents::index);
        route.post("/documents/preview-docx", documents::preview_docx);
        route.post("/documents/templates", documents::store_template);
        route.put("/documents/templates/{id}", documents::update_template);
        route.delete("/documents/templates/{id}", documents::destroy_template);

        route.get("/links", links::index);
        route.post("/links", links::store);
        route.get("/links/{link}", links::show);
        route.put("/links/{link}/draft", links::update_draft);
        route.post("/links/{link}/publish", links::publish);
        route.post("/links/{link}/deactivate", links::deactivate);
        route.get("/links/{link}/qr", links::qr);

        route.get("/pages", pages::index);
        route.post("/pages", pages::store);
        route
            .post("/pages/lookup-dataset", pages::create_lookup_dataset)
            .middleware(LimitBody::megabytes(8));
        route
            .post("/pages/html/validate", pages::validate_html)
            .middleware(LimitBody::megabytes(2));
        route.get("/pages/{page}", pages::show);
        route.delete("/pages/{page}", recycle_bin::delete_page);
        route.put("/pages/{page}/draft", pages::update_draft);
        route.post("/pages/{page}/template", pages::apply_template);
        route.get("/pages/{page}/html/preview", pages::html_preview);
        route
            .post("/pages/{page}/html", pages::store_html)
            .middleware(LimitBody::megabytes(2));
        route.post("/pages/{page}/html/activate", pages::activate_html);
        route.delete("/pages/{page}/html", pages::delete_html);
        route.post("/pages/{page}/publish", pages::publish);
        route.post("/pages/{page}/deactivate", pages::deactivate);
        route.post("/pages/{page}/readiness", pages::readiness);
        route.post("/pages/{page}/stage-tags", pages::create_stage_tag);
        route.patch("/pages/{page}/stage-tags/{tag}", pages::update_stage_tag);
        route.delete("/pages/{page}/stage-tags/{tag}", pages::delete_stage_tag);

        route.get("/microsites", microsites::index);
        route.post("/microsites", microsites::store);
        route.get("/microsites/{microsite}", microsites::show);
        route
            .post("/microsites/{microsite}/media", microsite_media::upload)
            .middleware(LimitUploads::bytes(
                crate::services::microsite_media::UPLOAD_REQUEST_LIMIT_BYTES,
            ));
        route.get("/microsites/{microsite}/media/{media}", microsite_media::show);
        route.delete("/microsites/{microsite}/media/{media}", microsite_media::destroy);
        route.put("/microsites/{microsite}/draft", microsites::update_draft);
        route.post("/microsites/{microsite}/publish", microsites::publish);
        route.post("/microsites/{microsite}/deactivate", microsites::deactivate);

        route.get("/responses", responses::index);
        route.get("/responses/{page}/dashboard/presentation", dashboard::presentation_show);
        route
            .put(
                "/responses/{page}/dashboard/presentation",
                dashboard::presentation_update,
            )
            .middleware(LimitBody::megabytes(1));
        route
            .post("/responses/{page}/dashboard/query", dashboard::query)
            .middleware(LimitBody::megabytes(1));
        route
            .post("/responses/{page}/query", dashboard::query_responses)
            .middleware(LimitBody::megabytes(1));
        route.patch("/responses/{submission}/status", responses::update_status);
        route.post("/responses/{asset}/{submission}/notes", responses::store_note);
        route.post(
            "/responses/{asset}/{submission}/clarifications",
            responses::store_clarification,
        );
        route.get(
            "/responses/{asset}/{submission}/clarifications/files/{file}",
            responses::clarification_file,
        );
        route.post(
            "/responses/{asset}/{submission}/discussion/actions",
            responses::discussion_action,
        );
        route
            .post(
                "/responses/{asset}/{submission}/discussion/attachments",
                responses::discussion_upload,
            )
            .middleware(LimitUploads::bytes(
                discussion_service::DISCUSSION_ATTACHMENT_REQUEST_LIMIT_BYTES,
            ));
        route.get(
            "/responses/{asset}/{submission}/discussion/attachments/{file}",
            responses::discussion_attachment,
        );
        route.post(
            "/responses/{asset}/{submission}/discussion/read",
            responses::discussion_read,
        );
        route.post(
            "/responses/{asset}/{submission}/discussion/links",
            responses::discussion_link,
        );
        route.get("/responses/{asset}/{submission}/access", responses::access_list);
        route.post(
            "/responses/{asset}/{submission}/whatsapp-intent",
            responses::whatsapp_intent,
        );
        route.get("/responses/{asset}/{submission}/documents", document_issuance::show);
        route.post("/responses/{asset}/{submission}/documents", document_issuance::issue);
        route.post("/responses/{asset}/{submission}/ticket/revoke", checkin::revoke_ticket);

        route.get("/analytics", analytics::index);
        route.get("/officers", officers::index);
        route.post("/officers/reassign", officers::reassign);
        route.post("/responses/{asset}/{submission}/claim", officers::claim);

        route.get("/check-in", checkin::index);
        route.post("/check-in", checkin::store);

        route.get("/reports", reports::index);
        route.post("/reports/exports", reports::store_export);
        route.get("/reports/download/{token}", reports::download);

        route.get("/operations", operations::index);
        route.post("/operations/jobs/{kind}/{id}/{action}", operations::action);

        route.get("/library", library::index);
        route
            .post("/library-assets", library::store)
            .middleware(LimitBody::megabytes(12));
        route.get("/library-assets/{id}", library::show_asset);
        route.get("/library-assets/{id}/download", library::download);
        route.delete("/library-assets/{id}", library::destroy);
        route
            .patch("/library-assets/{id}", library::update_asset)
            .middleware(LimitBody::megabytes(1));
        route.get("/library-assets/{id}/shares", library::shares_index);
        route
            .put("/library-assets/{id}/shares", library::shares_replace)
            .middleware(LimitBody::megabytes(1));
        route.get("/library-assets/{id}/share-access", library::share_access);

        route.get("/master-data", master_data::index);
        route
            .post("/master-data/datasets", master_data::store_dataset)
            .middleware(LimitBody::megabytes(16));
        route
            .put("/master-data/datasets/{dataset}", master_data::update_dataset)
            .middleware(LimitBody::megabytes(16));
        route.delete("/master-data/datasets/{dataset}", master_data::destroy_dataset);
        route.post("/master-data/option-lists", master_data::store_option_list);
        route.put(
            "/master-data/option-lists/{option_list}",
            master_data::update_option_list,
        );
        route.put(
            "/master-data/option-lists/{option_list}/publication",
            master_data::publish_option_list,
        );
        route.delete(
            "/master-data/option-lists/{option_list}",
            master_data::destroy_option_list,
        );

        route.get("/recycle-bin", recycle_bin::index);
        route.post("/recycle-bin/{module}/{id}/restore", recycle_bin::restore);
        route.post("/recycle-bin/{module}/{id}/purge", recycle_bin::purge);
        route.post("/trash/policy", recycle_bin::update_policy);

        route.get("/governance", governance::index);
        route.get("/governance/samples/{entity}", governance::sample_csv);
        route
            .post("/governance/staging/preview", governance::staging_preview)
            .middleware(LimitBody::megabytes(16));
        route
            .post("/governance/staging/commit", governance::staging_commit)
            .middleware(LimitBody::megabytes(16));
        route.post("/governance/snapshots/trigger", governance::trigger_snapshot);
        route.get("/governance/snapshots/export-sql", governance::export_sql);
        route.get("/governance/snapshots/export-json", governance::export_json);
        route.get("/governance/snapshots/{id}/download", governance::download_snapshot);
        route.post("/governance/factory-reset", governance::factory_reset);
    });

    route.get("/auth/google/visitor/redirect", visitor_auth::redirect);
    route.get("/auth/google/visitor/callback", visitor_auth::callback);

    route.get("/f/{slug}", library::public_show);
    route.get("/p/{slug}", public_pages::show);
    route.get("/track/{slug}", public_pages::tracking);
    route.get("/track/{slug}/{token}", public_pages::tracking_with_token);
    route.get("/clarify/{token}", public_pages::clarify);
    route.get("/discussion-access", public_pages::discussion_landing);
    route.get("/discussion-access/{token}", public_pages::discussion_landing_token);
    route.get("/action/{token}", public_pages::action_landing);
    route.get("/actions/{token}", public_pages::action_landing);
    route.get("/m/{slug}", public_microsites::show);
    route.get("/shared-report/{slug}", shared_reports_public::show);
    route.get("/activate/{token}", invitations::activate);
    route.post("/activate/{token}", invitations::accept);

    route.fallback(async || laravel::abort(404));
}
