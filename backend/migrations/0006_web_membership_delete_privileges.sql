DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'pt_web') THEN
        EXECUTE 'GRANT DELETE ON TABLE public.github_org_memberships TO pt_web';
        EXECUTE 'GRANT DELETE ON TABLE public.github_team_memberships TO pt_web';
    END IF;
END $$;
