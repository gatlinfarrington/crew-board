-- CrewBoard Phase 3 Schema Extensions
-- Adds work hours & HQ coordinates on tenants, optional crew linkage on users,
-- crew skills, multi-day time-off date ranges, job billing metadata & expanded
-- status values, immutable note author names, and customer request statuses.

-- 1. Tenants: work hours & HQ coordinates
ALTER TABLE tenants
    ADD COLUMN IF NOT EXISTS work_start_hour SMALLINT NOT NULL DEFAULT 7
        CHECK (work_start_hour >= 0 AND work_start_hour <= 22),
    ADD COLUMN IF NOT EXISTS work_end_hour SMALLINT NOT NULL DEFAULT 18
        CHECK (work_end_hour >= 1 AND work_end_hour <= 24),
    ADD COLUMN IF NOT EXISTS hq_lat DOUBLE PRECISION,
    ADD COLUMN IF NOT EXISTS hq_lng DOUBLE PRECISION;

ALTER TABLE tenants
    DROP CONSTRAINT IF EXISTS tenants_work_hours_check;
ALTER TABLE tenants
    ADD CONSTRAINT tenants_work_hours_check CHECK (work_end_hour > work_start_hour);

-- 2. Users: optional crew linkage for field crew RBAC scoping
ALTER TABLE users
    ADD COLUMN IF NOT EXISTS crew_id UUID REFERENCES crews(id) ON DELETE SET NULL;

CREATE INDEX IF NOT EXISTS idx_users_tenant_crew ON users (tenant_id, crew_id)
    WHERE crew_id IS NOT NULL;

-- 3. Crews: structured skill tags for skill-aware auto-assignment
ALTER TABLE crews
    ADD COLUMN IF NOT EXISTS skills TEXT[] NOT NULL DEFAULT '{}';

-- 4. Time-off blocks: support multi-day spans (date_end >= scheduled_date)
ALTER TABLE time_off_blocks
    ADD COLUMN IF NOT EXISTS date_end DATE;

UPDATE time_off_blocks SET date_end = scheduled_date WHERE date_end IS NULL;

ALTER TABLE time_off_blocks
    ALTER COLUMN date_end SET NOT NULL;

ALTER TABLE time_off_blocks
    DROP CONSTRAINT IF EXISTS time_off_blocks_date_range_check;
ALTER TABLE time_off_blocks
    ADD CONSTRAINT time_off_blocks_date_range_check CHECK (date_end >= scheduled_date);

CREATE INDEX IF NOT EXISTS idx_time_off_tenant_range
    ON time_off_blocks (tenant_id, scheduled_date, date_end, crew_id);

-- 5. Jobs: expanded status & billing metadata
ALTER TABLE jobs
    ADD COLUMN IF NOT EXISTS invoice_number TEXT NOT NULL DEFAULT '',
    ADD COLUMN IF NOT EXISTS billed_at TIMESTAMPTZ,
    ADD COLUMN IF NOT EXISTS paid_at TIMESTAMPTZ;

ALTER TABLE jobs
    DROP CONSTRAINT IF EXISTS jobs_status_check;
ALTER TABLE jobs
    ADD CONSTRAINT jobs_status_check CHECK (
        status IN (
            'scheduled',
            'en_route',
            'in_progress',
            'done',
            'completed',
            'needs_attention',
            'cancelled'
        )
    );

ALTER TABLE jobs
    DROP CONSTRAINT IF EXISTS jobs_billing_status_check;
ALTER TABLE jobs
    ADD CONSTRAINT jobs_billing_status_check CHECK (
        billing_status IN ('unbilled', 'ready', 'ready_to_bill', 'invoiced', 'paid')
    );

-- 6. Field notes: preserve immutable author display name
ALTER TABLE job_field_notes
    ADD COLUMN IF NOT EXISTS author_name TEXT NOT NULL DEFAULT '';

-- 7. Customer requests: support new / scheduled / on_board / archived lifecycle
ALTER TABLE customer_requests
    DROP CONSTRAINT IF EXISTS customer_requests_status_check;
ALTER TABLE customer_requests
    ADD CONSTRAINT customer_requests_status_check CHECK (
        status IN ('new', 'scheduled', 'on_board', 'archived')
    );
