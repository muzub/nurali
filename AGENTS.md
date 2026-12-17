# Laravel for Rust Application

This is a full-stack Laravel for Rust application with an Inertia + React + TypeScript + Tailwind frontend.

## Project Layout

- `src/app.rs` — Application configuration (`Application::configure()`), migrations, auth, routing, and middleware.
- `src/routes/` — Route definitions (`web.rs`, `api.rs`, `channels.rs`).
- `src/http/handlers/` — Request handlers organized by resource.
- `src/http/middleware/` — Application middleware (including `HandleInertiaRequests`).
- `src/models/` — Database models and factories.
- `src/config/` — Application configuration structs.
- `src/console/` — Console commands.
- `src/events/` & `src/listeners/` — Application events and listeners.
- `database/migrations/` — Database migrations.
- `resources/js/pages/` — Inertia React page components.
- `tests/` — Feature and direct component tests (`#[laravel::test]`).

## Commands

- Run tests: `cargo test` (filter by name, e.g. `cargo test posts`)
- Run app commands: `laravel <command>` (e.g. `laravel route:list`, `laravel list`, `laravel migrate`), or `cargo run -- <command>` if the `laravel` CLI is not installed
- Lint Rust: `cargo clippy --all-targets`
- Format Rust: `cargo fmt`
- Typecheck frontend: `npm run types:check`
- Lint/format frontend: `npm run check` / `npm run check:fix`
- Build frontend assets: `npm run build` (or `npm run build:ssr` for SSR)

## Conventions

- Check the installed framework docs first. Never guess Laravel for Rust APIs from Laravel PHP or other Rust frameworks—use the `writing-laravel-rust-apps` skill to locate and read the exact Markdown docs for the installed `laravel-rust` version.
- Check sibling files before adding new code and match the application's existing patterns. Be disciplined about creating new folders—organize cleanly by domain, keep a model's factory and policy in the same file as the model, and group small sets of events or listeners together rather than splitting every type into its own file.
- Keep handlers lean and resource-oriented, using standard CRUD actions (`index`, `show`, `create`, `store`, `edit`, `update`, `destroy`). When an operation doesn't fit those verbs, create a focused sub-resource handler module rather than adding custom verb functions to an existing resource.
- Write expressive, direct, idiomatic Rust. Favor clear domain names, short cohesive functions, and shallow structure over layers of indirection (no speculative repositories or abstract wrappers). Use comments sparingly—only for a non-obvious *why*, never to narrate what the code does.
- Keep tests straightforward and focused on app behavior. Write HTTP feature tests (`app.get`, `app.post`, etc.) with subsystem fakes (`queue::fake`, `mail::fake`, etc.), and test jobs, listeners, and scheduled logic directly in their own test files. Verify changes with real tests rather than throwaway scripts, and do not test framework behavior itself.

## Skills

Load the relevant skill under `.agents/skills/` when working on these areas:

- `writing-laravel-rust-apps` — Locating version-matched framework docs, application structure, resource handlers, action functions, and Rust style.
- `database-and-models` — Models, typed queries, relationships, forward-only migrations, schema builder, and factories.
- `validation-and-input` — Typed request bodies (`Valid<T>`), query structs (`Query<T>`), authorization hooks, and custom rules.
- `auth-and-authorization` — Session/request authentication, auth pages, `#[policy]` structs, and permission checks.
- `queues-and-workflows` — Queued jobs, durable workflows, events, listeners, and scheduled tasks.
- `testing-laravel-rust-apps` — Writing feature tests, database/factory/seeder setup, faking subsystems, and testing jobs and scheduled code directly.
- `inertia-frontend` — Building Inertia v3 + React + TypeScript pages, forms, shared props, and Vite Plus assets.
- `upgrading-laravel-rust` — Upgrading `laravel-rust` to the latest release and applying applicable changes from the bundled `docs/upgrade.md`.

## Architecture Guardrails (Web-First, Mobile-Ready)

- **No Business Logic in Handlers:** Inertia web handlers and future `/api/v1` handlers must stay thin. All business logic belongs in `src/services/` (or `src/actions/`).
- **Transport-Agnostic Services:** Services must never depend on HTTP request/response types, Inertia helpers, or browser session cookies. Pass plain input structs + `AuthUser` context and return typed `Result<DTO, AppError>`.
- **DTO-Only Boundaries:** Never serialize raw DB models directly to Inertia props or JSON responses. Always map through explicit structs in `src/dto/` and mirror their shapes in `resources/js/types/`.
- **Mobile-Safe Auth & Assets:** Authorization checks depend only on `AuthUser`, never on web session state. All exposed media/file fields must resolve to absolute or signed URLs.
- **API Parity Check:** Whenever adding a new feature for Inertia Web, verify that the underlying Service and DTO can be exposed directly via a stateless `/api/v1` JSON endpoint with zero refactoring.

## Nuralink Slice Map

- `src/auth/` — neutral `AuthUser`, permission catalog/policy, session user provider (`Principal`), and stateless bearer-token guard.
- `src/dto/` — request and response contracts shared by Inertia and `/api/v1` transports; mirrored in `resources/js/types/`.
- `src/services/` - transport-agnostic business operations returning `Result<DTO, AppError>` (`projects`, `roles`, `workspace_users`, `workspace_settings`, `shortlinks`, `qr`, `traffic`, `master_data`, `pages`, `checkin`, `response_insights`, `job_center`, `shared_reports`, `visitor_sessions`, `microsites`, `reports`, `message_templates`, `invitations`, `documents`, `document_docx`, `document_issuance`, `audit`, `api_tokens`, `library`, `google_auth`, `auth_security`, `sample_data`, `notifications`, `notification_channels`, `operations`, `backup`).
- `src/jobs/` - queued jobs (framework `Queueable`/`#[job]`): `SendOutboxEmailJob`, `ProcessExportJob`, dan `SendChannelAlertJob`, diproses `queue:work`.
- `DESIGN_SYSTEM.md` - Apple HIG-aligned design tokens, typography, surfaces, controls, motion, and usage rules for UI work.
- `src/support/` - `AppError`, error-to-HTTP rendering, and the `ClientIp` extractor (client IP resolved by global middleware from `request.ip()`, honoring `TRUSTED_PROXIES`).
- `src/http/handlers/` — thin Inertia handlers (`auth.rs`, `projects.rs`, `project_archives.rs`, `roles.rs`, `people_users.rs`, `invitations.rs`, `settings.rs`, `links.rs`, `master_data.rs`, `pages.rs`, `responses.rs`, `reports.rs`, `documents.rs`, `document_issuance.rs`) plus public page renderer (`public_pages.rs`), public native redirect handlers (`redirect_links.rs`) and JSON API handlers (`api/`).
- `src/http/middleware/` — `HandleInertiaRequests` and global security headers.
- `resources/js/` — `types/` (mirrors of Rust DTOs), `schemas/` (form validation), `lib/` (`format`, `access`, `masterCsv`, `optionCatalog`, `reportExport`, `messageTemplates`, `documents`, `documentIssuance`, `documentPrint`, `audit`, `rolePresets`), `components/ui/` (pure UI), `components/projects/`, `components/people/`, `components/invitations/`, `components/links/`, `components/master/`, `components/pages/`, `components/responses/`, `components/reports/`, `components/settings/` (audit log & API tokens panels), `components/documents/`, `components/library/`, `layouts/`, and Inertia page wrappers in `pages/` (`Projects/Index`, `Pages/Index`, `Pages/Public`, `Documents/Index`, `Library/Index`, `Links/Index`, `MasterData/Index`, `Responses/Index`, `Reports/Index`, `People/Users`, `People/Invitations`, `Invitations/Activate`, `People/Roles`, `Settings/Index`, `Auth/Login`).
- `ci/runner/` — self-hosted GitHub Actions runner used for CI on `152.118.116.155`.
- `database/seeders/production.rs` — production bootstrap seeder without demo data.
