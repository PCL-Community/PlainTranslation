DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'pt_web') THEN
        EXECUTE 'GRANT DELETE ON TABLE public.github_oauth_credentials TO pt_web';
        EXECUTE 'GRANT DELETE ON TABLE public.oauth_login_attempts TO pt_web';
        EXECUTE 'GRANT DELETE ON TABLE public.idempotency_keys TO pt_web';
        EXECUTE 'GRANT DELETE ON TABLE public.rate_limits TO pt_web';
        EXECUTE 'GRANT SELECT (component_id) ON TABLE public.component_credential_secrets TO pt_web';
    END IF;
END $$;
