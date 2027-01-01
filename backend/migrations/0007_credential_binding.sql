ALTER TABLE component_credentials ADD COLUMN bound_origin text;

UPDATE component_credentials cc
SET bound_origin = CASE c.git_scheme
    WHEN 'https' THEN 'https://' || c.git_host
        || CASE WHEN c.git_port <> 443 THEN ':' || c.git_port::text ELSE '' END
    WHEN 'ssh' THEN 'ssh://' || COALESCE(c.ssh_user, 'git') || '@' || c.git_host
        || CASE WHEN c.git_port <> 22 THEN ':' || c.git_port::text ELSE '' END
END
FROM components c
WHERE c.id = cc.component_id;

ALTER TABLE component_credentials ALTER COLUMN bound_origin SET NOT NULL;
ALTER TABLE component_credentials
    ADD CONSTRAINT component_credentials_bound_origin_check
    CHECK (char_length(bound_origin) BETWEEN 8 AND 512);
