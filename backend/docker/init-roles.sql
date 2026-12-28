-- Creates the non-superuser runtime role used by the Rust API.
-- Because PostgreSQL superusers and table owners bypass RLS by default,
-- all application queries connect as `crewboard_app` (NOSUPERUSER NOBYPASSRLS)
-- while migrations run as `crewboard_owner`.
DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'crewboard_app') THEN
        CREATE ROLE crewboard_app
            LOGIN
            PASSWORD 'crewboard_app_dev'
            NOSUPERUSER
            NOCREATEDB
            NOCREATEROLE
            NOBYPASSRLS;
    END IF;
END
$$;

GRANT CONNECT ON DATABASE crewboard TO crewboard_app;
GRANT USAGE ON SCHEMA public TO crewboard_app;

ALTER DEFAULT PRIVILEGES FOR ROLE crewboard_owner IN SCHEMA public
    GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO crewboard_app;

ALTER DEFAULT PRIVILEGES FOR ROLE crewboard_owner IN SCHEMA public
    GRANT USAGE, SELECT ON SEQUENCES TO crewboard_app;
