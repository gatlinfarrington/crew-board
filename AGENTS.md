# AGENTS.md — FSM SaaS Architecture & Engineering Standards

This document captures the locked-in technology stack, design system, reusable component architecture, security invariants, and phased delivery conventions for this multi-tenant Field Service Management (FSM) SaaS.

## 1. Locked-In Tech Stack

### Frontend (Phase 1 — Active Now: Frontend-Only Interactive Prototype)
- **Framework**: SvelteKit (Svelte 5 with Runes enforced) + TypeScript (`strict: true`).
- **Deployment Mode**: `@sveltejs/adapter-static` in SPA mode (`ssr = false` in `src/routes/+layout.ts`, `fallback: '200.html'`). No Node.js SSR server in production.
- **Preloading**: Global `data-sveltekit-preload-data="hover"` on `<body>` in `src/app.html`, overriding to `"tap"` on rapidly mutating dispatch views.
- **Styling & Icons**: Tailwind CSS v4 (`@tailwindcss/vite`) + `@lucide/svelte` + accessible Svelte 5 primitives (`bits-ui` as needed).
- **PWA & Client Strategy**: Mobile-first web app with PWA support included in the base tier, plus an optional native mobile app later backed by the same OpenAPI contract.
- **Mock-First Boundary**: Keep all Phase 1 demo state and seed data cleanly separated under `src/lib/data/` and `src/lib/stores/` with zero backend endpoints. Phase 2 swaps the data boundary for an OpenAPI-generated client (`openapi-typescript` + `openapi-fetch`) without rewriting UI views.

### Backend (Phase 2 — Planned: API-First Rust)
- **Runtime & HTTP**: Rust + `tokio` + `axum` + `tower` / `tower-http` (compression, CORS, security headers, request IDs, timeouts).
- **Database**: PostgreSQL + `sqlx` (compile-time checked SQL queries, explicit migrations, no ORM).
- **API Contract**: `utoipa` + `utoipa-axum` (`OpenApiRouter` + `routes!`) emitting OpenAPI 3.1 as the single source of truth for the SvelteKit SPA and any future mobile client.
- **Real-Time Dispatch**: Server-Sent Events (SSE) from Axum for live dispatch board updates.
- **Multi-Tenancy & Security**:
  - PostgreSQL Row-Level Security (RLS) enforced per-transaction via `SET LOCAL app.tenant_id = ...`.
  - Rust-native auth: `argon2` (Argon2id), HttpOnly `SameSite` session cookies for web/PWA, scoped Bearer tokens for optional mobile clients, TOTP MFA, RBAC, and immutable audit logs.
  - Explicit request/response DTOs; never serialize DB rows directly. Zero `.unwrap()` / `.expect()` in production request paths.

## 2. Design System, CSS Classes & Reusable Components (Single Source of Truth)
- **Never hardcode raw brand hex colors in Svelte templates.** Always use the semantic Tailwind v4 `@theme` tokens defined in `src/app.css`:
  - Surfaces & neutrals: `bg-bg` (`#F7F7F5`), `bg-surface` (`#FFFFFF`), `border-border` (`#E5E5E0`), `border-border-subtle` (`#F0F0EC`), `text-ink` (`#1A1A1A`), `text-muted` (`#5C5C57`).
  - Brand accent (Deep Burgundy / Oxblood): `bg-brand` / `text-brand` (`#7C1D3A`), `hover:bg-brand-hover` (`#61142C`), `bg-brand-soft` (`#FAF0F3`), `border-brand-border` (`#EBD1DA`).
  - Alert / overdue: `text-danger` / `bg-danger` (`#DC2626`).
- **Single Brand Config**: Keep the placeholder brand name (`CrewBoard`) and domain in `src/lib/config/brand.ts` so renaming takes one edit.
- **Shared Semantic CSS Classes (`src/app.css`, `@layer components`)**:
  - Surfaces: `.cb-card`, `.cb-card-muted`, `.cb-card-brand`, `.cb-nav-shell`
  - Buttons: `.cb-btn` + variant (`.cb-btn-primary`, `.cb-btn-secondary`, `.cb-btn-subtle`, `.cb-btn-dark`) + modifiers (`.cb-btn-pill`, `.cb-btn-sm`, `.cb-btn-lg`)
  - Form controls: `.cb-label`, `.cb-eyebrow`, `.cb-section-label`, `.cb-input`, `.cb-select`, `.cb-textarea`, `.cb-input-search`, `.cb-checkbox-row`
  - Filter/Segmented controls: `.cb-pill-tab`, `.cb-pill-tab-active`, `.cb-segmented`, `.cb-segmented-item`, `.cb-segmented-item-active`
 - Branded Leaflet Map extensions: `.cb-map-shell`, `.cb-map-canvas` (`.cb-map-style-clean` / `.cb-map-style-streets`), `.cb-map-hud`, `.cb-map-zoom-stack`, `.cb-map-pin-unassigned`, `.cb-map-pin-stop`, `.cb-map-pin-hq`, `.cb-map-tooltip`
- **Reusable UI Components (`src/lib/components/ui/`)**:
  - `BrandMark.svelte` — Logo mark + brand name + optional shop subtitle
  - `PageHeader.svelte` — Standard demo page header card with `actions` and `toolbar` snippets
  - `Modal.svelte` — Accessible centered modal with fade/scale transitions and explicit Close button
  - `FilterPills.svelte` — Generic typed filter tab strip with optional counts
  - `Badge.svelte` — Unified semantic status/label pill (`brand`, `neutral`, `blue`, `amber`, `green`, `red`)
  - `StatusLinkBox.svelte` — Reusable Customer Live Status copy/open card
- **Shared Browser & Formatting Helpers**:
 - `src/lib/utils/browser.ts`: `isBrowser`, `copyToClipboard`, `buildAbsoluteUrl`, `googleMapsUrl`, `downloadCsv`.
 - `src/lib/utils/format.ts`: `formatHour`, `formatWindow`, `formatCompactWindow`, `formatCurrency`, `billingLabel`, `STATUS_META`, `STATUS_TONE`.

## 3. Codebase Map (Token-Efficient Navigation)
Read only the specific files you are editing; **do not read `src/lib/data/seed.ts` (~1,180 lines) unless modifying mock Phoenix records.**
- **Styles & Brand**: `src/app.css` (all `@theme` tokens & `.cb-*` classes), `src/lib/config/brand.ts` (brand name/domain/contact).
- **Landing Page (`/`)**: `src/routes/+page.svelte` (thin layout), `src/lib/data/landing.ts` (all marketing copy/pricing/comparison data), and `src/lib/components/landing/` (`LandingNav`, `HeroSection`, `BeforeAfterSection`, `PricingSection`, `WhyUsSection`, `AuditFormSection`).
- **UI Primitives**: `src/lib/components/ui/` (`Badge`, `BrandMark`, `FilterPills`, `Modal`, `PageHeader`, `StatusLinkBox`).
- **App Shell & Overlays**: `src/lib/components/` (`FloatingNav`, `WorkOrderDrawer`, `NewJobModal`, `StatusPill`, `SavedBanner`, `FakeDataBadge`).
- **Dispatch Board (`/demo/board`)**: `src/routes/demo/board/+page.svelte` (header/filters) + `src/lib/components/board/` (`DailyDispatchGrid`, `WeeklyDispatchGrid`).
- **Other Demo & Public Routes**:
 - `src/routes/demo/print/+page.svelte` — Printable B&W crew sheets
 - `src/routes/demo/crew/+page.svelte` — Mobile crew view
 - `src/routes/demo/customers/+page.svelte` — Address-first customer directory
 - `src/routes/demo/requests/+page.svelte` — Incoming requests inbox
 - `src/routes/demo/equipment/+page.svelte` — Equipment check-out / return log
 - `src/routes/demo/billing/+page.svelte` — Billing prep & CSV export
 - `src/routes/demo/settings/+page.svelte` — Live shop settings & trade presets
 - `src/routes/request/+page.svelte` — Public customer request form
 - `src/routes/status/demo/+page.svelte` — Customer live job status tracker
- **State & Types**: `src/lib/types/fsm.ts` (all domain interfaces), `src/lib/stores/demo.svelte.ts` (reactive store + `localStorage` persistence).

## 4. Low-End Shop Hardware & Frontend Performance Rules
- Target older 4–8 GB shop desktops and inexpensive field tablets cleanly.
- Use `$derived` `Map` indexes in stores (`propertiesById`, `crewsById`, `jobsById`, `jobsByPropertyId`) for O(1) lookups in schedules and tables.
- Use Svelte 5 runes cleanly (`{const x = $derived(...)}` instead of deprecated `{@const ...}`, `$state.snapshot(...)` before cloning reactive state).
- Animate only GPU-composited properties (`transform`, `opacity`) and always honor `prefers-reduced-motion: reduce`.
- Avoid heavy runtime charting/animation libraries when clean CSS or built-in Svelte transitions suffice.

## 5. Usability Non-Negotiables
- Light mode only, Notion-clean simplicity understandable by non-technical office staff.
- Explicit text labels on every button (no unlabeled icon-only buttons or mystery three-dot menus).
- Generous typography (`15–16px` body) and roomy spacing.
- Explicit "Save Changes" buttons with a visible "Saved" confirmation banner.
- Quiet keyboard shortcuts (`/` focuses search, `N` opens New Job, `Escape` closes drawers/modals).
- Every page showing non-backend mock data displays a subtle corner `Fake data` indicator (hidden in `@media print`).

## 6. Development Commands
- `npm run dev` — Start local Vite dev server
- `npm run check` — Run `svelte-kit sync` and TypeScript/Svelte typechecking (must pass with 0 errors and 0 warnings)
- `npm run build` — Build static SPA output to `build/`
- Target Node LTS (`^20.19 || ^22.12 || >=24`) in CI/production.
