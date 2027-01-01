DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'pt_web') THEN
        EXECUTE 'GRANT UPDATE (updated_at) ON TABLE public.units TO pt_web';
    END IF;
END $$;
