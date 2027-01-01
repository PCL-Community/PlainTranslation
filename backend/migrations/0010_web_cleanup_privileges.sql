DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'pt_web') THEN
        EXECUTE 'GRANT DELETE ON TABLE public.sessions TO pt_web';
    END IF;
END $$;
