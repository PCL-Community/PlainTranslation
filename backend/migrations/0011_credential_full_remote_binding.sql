-- Credentials are now bound to the full canonical remote repository URL
-- (scheme, user, host, port and repository path), not only the origin.
UPDATE component_credentials cc
SET bound_origin = CASE c.git_scheme
    WHEN 'https' THEN 'https://' || c.git_host
        || CASE WHEN c.git_port <> 443 THEN ':' || c.git_port::text ELSE '' END
        || c.git_path
    WHEN 'ssh' THEN 'ssh://' || COALESCE(c.ssh_user, 'git') || '@' || c.git_host
        || CASE WHEN c.git_port <> 22 THEN ':' || c.git_port::text ELSE '' END
        || c.git_path
END
FROM components c
WHERE c.id = cc.component_id;

ALTER TABLE component_credentials
    DROP CONSTRAINT component_credentials_bound_origin_check;
ALTER TABLE component_credentials
    ADD CONSTRAINT component_credentials_bound_origin_check
    CHECK (char_length(bound_origin) BETWEEN 8 AND 2048);
