-- CrewBoard Multi-Tenant FSM Schema (Phase 1)
-- Enforces PostgreSQL Row-Level Security (RLS) on every tenant-owned table.

CREATE EXTENSION IF NOT EXISTS citext;

-- Helper returning the active transaction-scoped tenant UUID set via:
--   SET LOCAL app.tenant_id = '<uuid>';
CREATE OR REPLACE FUNCTION app_current_tenant_id()
RETURNS UUID
LANGUAGE sql
STABLE
AS $$
    SELECT NULLIF(current_setting('app.tenant_id', true), '')::uuid;
$$;

CREATE OR REPLACE FUNCTION set_updated_at()
RETURNS TRIGGER
LANGUAGE plpgsql
AS $$
BEGIN
    NEW.updated_at = now();
    RETURN NEW;
END;
$$;

-- ============================================================================
-- 1. Tenants (global registry; resolved by Host/subdomain before tenant tx)
-- ============================================================================
CREATE TABLE tenants (
    id                      UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    shop_name               TEXT NOT NULL,
    subdomain               CITEXT NOT NULL UNIQUE,
    custom_domain           CITEXT UNIQUE,
    city_region             TEXT NOT NULL DEFAULT '',
    shop_phone              TEXT NOT NULL DEFAULT '',
    timezone                TEXT NOT NULL DEFAULT 'America/Phoenix',
    plan                    TEXT NOT NULL DEFAULT 'core'
                            CHECK (plan IN ('core', 'pro', 'custom')),
    seat_limit              SMALLINT NOT NULL DEFAULT 15
                            CHECK (seat_limit > 0),
    brand_accent            TEXT NOT NULL DEFAULT 'burgundy'
                            CHECK (brand_accent IN ('burgundy', 'cobalt', 'forest', 'slate', 'terracotta')),
    trade_preset            TEXT NOT NULL DEFAULT 'general_contracting'
                            CHECK (trade_preset IN ('general_contracting', 'restoration_carpet', 'hvac_plumbing')),
    terminology             TEXT NOT NULL DEFAULT 'Crew'
                            CHECK (terminology IN ('Crew', 'Tech', 'Truck')),
    modules                 JSONB NOT NULL DEFAULT '{"requests":true,"equipment":false,"billing":false}'::jsonb,
    features                JSONB NOT NULL DEFAULT '{"dispatchMap":true,"weekView":true,"monthView":true,"timeOff":true,"autoAssign":true,"printSheets":true,"mobileCrewApp":true,"customerLiveStatus":true,"csvExport":false}'::jsonb,
    print_fields            JSONB NOT NULL DEFAULT '{"showCustomerPhone":true,"showGateNotes":true,"showChecklist":true,"showEquipment":true,"showSignatureBox":true}'::jsonb,
    next_job_number         INTEGER NOT NULL DEFAULT 1001 CHECK (next_job_number > 0),
    stripe_customer_id      TEXT UNIQUE,
    stripe_subscription_id  TEXT UNIQUE,
    created_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at              TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TRIGGER trg_tenants_updated_at
    BEFORE UPDATE ON tenants
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- ============================================================================
-- 2. Users, Sessions & TOTP MFA (tenant-scoped)
-- ============================================================================
CREATE TABLE users (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id       UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    email           CITEXT NOT NULL,
    full_name       TEXT NOT NULL,
    phone           TEXT NOT NULL DEFAULT '',
    role            TEXT NOT NULL CHECK (role IN ('owner', 'dispatcher', 'crew_lead', 'tech')),
    password_hash   TEXT NOT NULL,
    mfa_enabled     BOOLEAN NOT NULL DEFAULT false,
    active          BOOLEAN NOT NULL DEFAULT true,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (tenant_id, email)
);

CREATE INDEX idx_users_tenant_role ON users (tenant_id, role) WHERE active;

CREATE TRIGGER trg_users_updated_at
    BEFORE UPDATE ON users
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE user_sessions (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id       UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    user_id         UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    token_hash      BYTEA NOT NULL UNIQUE,
    client_kind     TEXT NOT NULL DEFAULT 'web' CHECK (client_kind IN ('web', 'mobile_bearer')),
    user_agent      TEXT NOT NULL DEFAULT '',
    ip_address      INET,
    expires_at      TIMESTAMPTZ NOT NULL,
    revoked_at      TIMESTAMPTZ,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX idx_user_sessions_user ON user_sessions (tenant_id, user_id) WHERE revoked_at IS NULL;

CREATE TABLE user_mfa_totp (
    user_id                 UUID PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    tenant_id               UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    secret_encrypted        BYTEA NOT NULL,
    recovery_code_hashes    TEXT[] NOT NULL DEFAULT '{}',
    verified_at             TIMESTAMPTZ,
    created_at              TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- ============================================================================
-- 3. Crews & Time-Off Blocks
-- ============================================================================
CREATE TABLE crews (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id       UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    name            TEXT NOT NULL,
    lead_name       TEXT NOT NULL DEFAULT '',
    members         JSONB NOT NULL DEFAULT '[]'::jsonb,
    truck_number    TEXT NOT NULL DEFAULT '',
    specialty       TEXT NOT NULL DEFAULT '',
    phone           TEXT NOT NULL DEFAULT '',
    color_accent    TEXT NOT NULL DEFAULT '#7C1D3A',
    sort_order      SMALLINT NOT NULL DEFAULT 0,
    active          BOOLEAN NOT NULL DEFAULT true,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (tenant_id, name)
);

CREATE TRIGGER trg_crews_updated_at
    BEFORE UPDATE ON crews
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE time_off_blocks (
    id                  UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id           UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    crew_id             UUID NOT NULL REFERENCES crews(id) ON DELETE CASCADE,
    member_name         TEXT,
    scheduled_date      DATE NOT NULL,
    start_minute        SMALLINT NOT NULL CHECK (start_minute >= 0 AND start_minute < 1440),
    duration_minutes    SMALLINT NOT NULL CHECK (duration_minutes > 0 AND duration_minutes <= 1440),
    reason              TEXT NOT NULL DEFAULT '',
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX idx_time_off_tenant_date ON time_off_blocks (tenant_id, scheduled_date, crew_id);

-- ============================================================================
-- 4. Properties (Address-First Customer Directory)
-- ============================================================================
CREATE TABLE properties (
    id                  UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id           UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    street              TEXT NOT NULL,
    city                TEXT NOT NULL,
    state               TEXT NOT NULL DEFAULT '',
    zip                 TEXT NOT NULL DEFAULT '',
    normalized_address  TEXT NOT NULL,
    customer_name       TEXT NOT NULL,
    customer_phone      TEXT NOT NULL DEFAULT '',
    customer_email      TEXT NOT NULL DEFAULT '',
    property_type       TEXT NOT NULL DEFAULT 'Residential'
                        CHECK (property_type IN ('Residential', 'Commercial', 'HOA / Multi-Unit')),
    gate_code           TEXT NOT NULL DEFAULT '',
    access_notes        TEXT NOT NULL DEFAULT '',
    lat                 DOUBLE PRECISION,
    lng                 DOUBLE PRECISION,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (tenant_id, normalized_address)
);

CREATE INDEX idx_properties_tenant_customer ON properties (tenant_id, customer_name);

CREATE TRIGGER trg_properties_updated_at
    BEFORE UPDATE ON properties
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- ============================================================================
-- 5. Jobs (Work Orders), Checklists & Field Notes
-- ============================================================================
CREATE TABLE jobs (
    id                  UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id           UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    job_number          TEXT NOT NULL,
    title               TEXT NOT NULL,
    trade_tag           TEXT NOT NULL DEFAULT '',
    property_id         UUID NOT NULL REFERENCES properties(id) ON DELETE RESTRICT,
    crew_id             UUID REFERENCES crews(id) ON DELETE SET NULL,
    scheduled_date      DATE NOT NULL,
    start_minute        SMALLINT NOT NULL CHECK (start_minute >= 0 AND start_minute < 1440),
    duration_minutes    SMALLINT NOT NULL CHECK (duration_minutes > 0 AND duration_minutes <= 1440),
    status              TEXT NOT NULL DEFAULT 'scheduled'
                        CHECK (status IN ('scheduled', 'in_progress', 'done', 'needs_attention', 'cancelled')),
    billing_status      TEXT NOT NULL DEFAULT 'ready'
                        CHECK (billing_status IN ('ready', 'invoiced', 'paid')),
    amount_cents        BIGINT NOT NULL DEFAULT 0 CHECK (amount_cents >= 0),
    office_notes        TEXT NOT NULL DEFAULT '',
    crew_notes          TEXT NOT NULL DEFAULT '',
    status_token        TEXT NOT NULL UNIQUE,
    version             INTEGER NOT NULL DEFAULT 1 CHECK (version > 0),
    started_at          TIMESTAMPTZ,
    completed_at        TIMESTAMPTZ,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (tenant_id, job_number)
);

CREATE INDEX idx_jobs_tenant_date ON jobs (tenant_id, scheduled_date, crew_id);
CREATE INDEX idx_jobs_tenant_property ON jobs (tenant_id, property_id, scheduled_date DESC);
CREATE INDEX idx_jobs_tenant_billing ON jobs (tenant_id, status, billing_status, scheduled_date DESC);

CREATE TRIGGER trg_jobs_updated_at
    BEFORE UPDATE ON jobs
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE job_checklist_items (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id   UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    job_id      UUID NOT NULL REFERENCES jobs(id) ON DELETE CASCADE,
    position    SMALLINT NOT NULL DEFAULT 0,
    label       TEXT NOT NULL,
    done        BOOLEAN NOT NULL DEFAULT false,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX idx_checklist_job ON job_checklist_items (tenant_id, job_id, position);

CREATE TABLE job_field_notes (
    id                  UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id           UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    job_id              UUID NOT NULL REFERENCES jobs(id) ON DELETE CASCADE,
    author_user_id      UUID REFERENCES users(id) ON DELETE SET NULL,
    body                TEXT NOT NULL,
    customer_visible    BOOLEAN NOT NULL DEFAULT false,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX idx_field_notes_job ON job_field_notes (tenant_id, job_id, created_at DESC);

-- ============================================================================
-- 6. Incoming Customer Requests
-- ============================================================================
CREATE TABLE customer_requests (
    id                  UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id           UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    customer_name       TEXT NOT NULL,
    customer_phone      TEXT NOT NULL DEFAULT '',
    customer_email      TEXT NOT NULL DEFAULT '',
    street              TEXT NOT NULL,
    city                TEXT NOT NULL DEFAULT '',
    zip                 TEXT NOT NULL DEFAULT '',
    service_type        TEXT NOT NULL DEFAULT '',
    preferred_window    TEXT NOT NULL DEFAULT '',
    description         TEXT NOT NULL DEFAULT '',
    access_notes        TEXT NOT NULL DEFAULT '',
    status              TEXT NOT NULL DEFAULT 'new' CHECK (status IN ('new', 'on_board')),
    linked_job_id       UUID REFERENCES jobs(id) ON DELETE SET NULL,
    status_token        TEXT NOT NULL UNIQUE,
    received_at         TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX idx_requests_tenant_status ON customer_requests (tenant_id, status, received_at DESC);

-- ============================================================================
-- 7. Equipment Inventory & Append-Only Checkout Log (Pro Tier)
-- ============================================================================
CREATE TABLE equipment_items (
    id                  UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id           UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    name                TEXT NOT NULL,
    asset_tag           TEXT NOT NULL,
    category            TEXT NOT NULL
                        CHECK (category IN ('Trailer', 'Power', 'Drying', 'Floor Care', 'Diagnostics')),
    status              TEXT NOT NULL DEFAULT 'available'
                        CHECK (status IN ('available', 'checked_out')),
    assigned_crew_id    UUID REFERENCES crews(id) ON DELETE SET NULL,
    assigned_job_id     UUID REFERENCES jobs(id) ON DELETE SET NULL,
    notes               TEXT NOT NULL DEFAULT '',
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (tenant_id, asset_tag)
);

CREATE INDEX idx_equipment_tenant_status ON equipment_items (tenant_id, status);

CREATE TRIGGER trg_equipment_updated_at
    BEFORE UPDATE ON equipment_items
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE equipment_checkout_logs (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id       UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    equipment_id    UUID NOT NULL REFERENCES equipment_items(id) ON DELETE CASCADE,
    action          TEXT NOT NULL CHECK (action IN ('checked_out', 'returned')),
    crew_id         UUID REFERENCES crews(id) ON DELETE SET NULL,
    job_id          UUID REFERENCES jobs(id) ON DELETE SET NULL,
    actor_user_id   UUID REFERENCES users(id) ON DELETE SET NULL,
    notes           TEXT NOT NULL DEFAULT '',
    occurred_at     TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX idx_equipment_logs_item ON equipment_checkout_logs (tenant_id, equipment_id, occurred_at DESC);

-- ============================================================================
-- 8. Immutable Audit Logs & Transactional Outbox Queue
-- ============================================================================
CREATE TABLE audit_logs (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id       UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    actor_user_id   UUID REFERENCES users(id) ON DELETE SET NULL,
    action          TEXT NOT NULL,
    entity_type     TEXT NOT NULL,
    entity_id       UUID,
    metadata        JSONB NOT NULL DEFAULT '{}'::jsonb,
    ip_address      INET,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX idx_audit_logs_tenant_time ON audit_logs (tenant_id, created_at DESC);

CREATE TABLE outbox_jobs (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id       UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    kind            TEXT NOT NULL,
    payload         JSONB NOT NULL,
    run_after       TIMESTAMPTZ NOT NULL DEFAULT now(),
    attempts        SMALLINT NOT NULL DEFAULT 0,
    last_error      TEXT,
    locked_at       TIMESTAMPTZ,
    completed_at    TIMESTAMPTZ,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX idx_outbox_pending ON outbox_jobs (run_after) WHERE completed_at IS NULL;

-- ============================================================================
-- 9. Row-Level Security (RLS) on Every Tenant-Owned Table
-- ============================================================================
DO $$
DECLARE
    tbl TEXT;
    tenant_tables TEXT[] := ARRAY[
        'users',
        'user_sessions',
        'user_mfa_totp',
        'crews',
        'time_off_blocks',
        'properties',
        'jobs',
        'job_checklist_items',
        'job_field_notes',
        'customer_requests',
        'equipment_items',
        'equipment_checkout_logs',
        'audit_logs',
        'outbox_jobs'
    ];
BEGIN
    FOREACH tbl IN ARRAY tenant_tables LOOP
        EXECUTE format('ALTER TABLE %I ENABLE ROW LEVEL SECURITY', tbl);
        EXECUTE format('ALTER TABLE %I FORCE ROW LEVEL SECURITY', tbl);
        EXECUTE format(
            'CREATE POLICY tenant_isolation ON %I
             USING (tenant_id = app_current_tenant_id())
             WITH CHECK (tenant_id = app_current_tenant_id())',
            tbl
        );
    END LOOP;
END
$$;

-- Ensure runtime role has least-privilege DML access when present
DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'crewboard_app') THEN
        GRANT USAGE ON SCHEMA public TO crewboard_app;
        GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA public TO crewboard_app;
        GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA public TO crewboard_app;
        -- Audit logs are append-only for the runtime API role
        REVOKE UPDATE, DELETE ON audit_logs FROM crewboard_app;
    END IF;
END
$$;
