ALTER TABLE units
    ADD COLUMN preserve_space boolean NOT NULL DEFAULT false;

DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'pt_web') THEN
        EXECUTE 'GRANT DELETE ON TABLE public.votes TO pt_web';
    END IF;
END $$;
