DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'pt_sync') THEN
        EXECUTE 'GRANT DELETE ON TABLE public.unit_reference_texts TO pt_sync';
        EXECUTE 'GRANT DELETE ON TABLE public.repo_baselines TO pt_sync';
    END IF;
END $$;
