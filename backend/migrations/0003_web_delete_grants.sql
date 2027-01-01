DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'pt_web') THEN
        EXECUTE 'GRANT DELETE ON TABLE public.resource_group_files TO pt_web';
        EXECUTE 'GRANT DELETE ON TABLE public.project_locales TO pt_web';
        EXECUTE 'GRANT DELETE ON TABLE public.glossary_translations TO pt_web';
        EXECUTE 'GRANT DELETE ON TABLE public.glossary_terms TO pt_web';
    END IF;
END $$;
