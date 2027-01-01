DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'pt_sync') THEN
        EXECUTE 'REVOKE ALL PRIVILEGES ON ALL TABLES IN SCHEMA public FROM pt_sync';
        EXECUTE 'REVOKE ALL PRIVILEGES ON ALL SEQUENCES IN SCHEMA public FROM pt_sync';
        EXECUTE 'GRANT USAGE ON SCHEMA public TO pt_sync';
        EXECUTE 'GRANT SELECT ON TABLE public.projects, public.project_locales,
                 public.git_host_keys, public.resource_groups, public.resource_group_files,
                 public.votes, public.component_credential_secrets TO pt_sync';
        EXECUTE 'GRANT SELECT, UPDATE ON TABLE public.components,
                 public.component_credentials, public.rounds, public.suggestions TO pt_sync';
        EXECUTE 'GRANT SELECT, INSERT, UPDATE ON TABLE public.units,
                 public.unit_reference_texts, public.repo_baselines, public.finalizations,
                 public.sync_conflicts, public.sync_runs, public.jobs TO pt_sync';
        EXECUTE 'GRANT DELETE ON TABLE public.unit_reference_texts, public.repo_baselines TO pt_sync';
        EXECUTE 'GRANT SELECT, INSERT, DELETE ON TABLE public.parser_jobs TO pt_sync';
        EXECUTE 'GRANT INSERT ON TABLE public.audit_events TO pt_sync';
        EXECUTE 'GRANT USAGE, SELECT ON SEQUENCE public.audit_events_id_seq TO pt_sync';
    END IF;

    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'pt_web') THEN
        EXECUTE 'GRANT DELETE ON TABLE public.component_credentials,
                 public.component_credential_secrets TO pt_web';
        EXECUTE 'REVOKE INSERT, UPDATE ON TABLE public.units FROM pt_web';
        EXECUTE 'REVOKE INSERT, UPDATE ON TABLE public.unit_reference_texts FROM pt_web';
        EXECUTE 'REVOKE INSERT, UPDATE ON TABLE public.repo_baselines FROM pt_web';
        EXECUTE 'REVOKE UPDATE ON TABLE public.sync_runs FROM pt_web';
        EXECUTE 'REVOKE UPDATE ON TABLE public.jobs FROM pt_web';
    END IF;
END $$;
