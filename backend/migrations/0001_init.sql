CREATE TABLE users (
    id uuid PRIMARY KEY,
    github_id bigint NOT NULL UNIQUE,
    github_login text NOT NULL,
    display_name text,
    account_created_at timestamptz NOT NULL,
    primary_email_domain text,
    email_verified boolean NOT NULL DEFAULT false,
    facts_synced_at timestamptz,
    facts_status text NOT NULL DEFAULT 'missing'
        CHECK (facts_status IN ('missing', 'ok', 'partial', 'error')),
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE github_org_memberships (
    user_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    org_id bigint NOT NULL,
    org_login text NOT NULL,
    synced_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, org_id)
);

CREATE INDEX github_org_memberships_org_idx ON github_org_memberships (org_id, user_id);

CREATE TABLE github_team_memberships (
    user_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    org_id bigint NOT NULL,
    team_id bigint NOT NULL,
    team_slug text NOT NULL,
    synced_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, team_id)
);

CREATE INDEX github_team_memberships_team_idx ON github_team_memberships (team_id, user_id);

CREATE TABLE github_oauth_credentials (
    user_id uuid PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    token_ciphertext bytea NOT NULL,
    key_id text NOT NULL,
    refresh_expires_at timestamptz,
    scopes text NOT NULL DEFAULT '',
    updated_at timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE oauth_login_attempts (
    id uuid PRIMARY KEY,
    state_hmac bytea NOT NULL UNIQUE,
    browser_hmac bytea NOT NULL,
    verifier_ciphertext bytea NOT NULL,
    key_id text NOT NULL,
    redirect_uri text NOT NULL,
    return_to text NOT NULL,
    expires_at timestamptz NOT NULL,
    consumed_at timestamptz,
    created_at timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX oauth_login_attempts_expires_idx ON oauth_login_attempts (expires_at);

CREATE TABLE sessions (
    id uuid PRIMARY KEY,
    user_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    token_hmac bytea NOT NULL UNIQUE,
    created_at timestamptz NOT NULL DEFAULT now(),
    last_seen_at timestamptz NOT NULL DEFAULT now(),
    idle_expires_at timestamptz NOT NULL,
    absolute_expires_at timestamptz NOT NULL,
    revoked_at timestamptz
);

CREATE INDEX sessions_user_idx ON sessions (user_id) WHERE revoked_at IS NULL;

CREATE TABLE projects (
    id uuid PRIMARY KEY,
    name text NOT NULL CHECK (char_length(name) BETWEEN 1 AND 120),
    description text NOT NULL DEFAULT '' CHECK (char_length(description) <= 4000),
    visibility text NOT NULL CHECK (visibility IN ('authenticated', 'restricted')),
    source_locale text NOT NULL
        CHECK (source_locale ~ '^[A-Za-z]{2,8}(-[A-Za-z0-9]{1,8})*$'),
    reference_locale text
        CHECK (reference_locale IS NULL OR reference_locale ~ '^[A-Za-z]{2,8}(-[A-Za-z0-9]{1,8})*$'),
    finalize_mode text NOT NULL CHECK (finalize_mode IN ('manual', 'vote')),
    vote_min_votes integer NOT NULL DEFAULT 2 CHECK (vote_min_votes BETWEEN 1 AND 1000),
    vote_min_participants integer NOT NULL DEFAULT 2 CHECK (vote_min_participants BETWEEN 1 AND 10000),
    vote_duration_hours integer NOT NULL DEFAULT 168 CHECK (vote_duration_hours BETWEEN 1 AND 2160),
    sync_interval_minutes integer NOT NULL DEFAULT 15 CHECK (sync_interval_minutes BETWEEN 1 AND 10080),
    created_by uuid REFERENCES users(id) ON DELETE SET NULL,
    archived_at timestamptz,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    CHECK (reference_locale IS NULL OR reference_locale <> source_locale)
);

CREATE TABLE project_locales (
    project_id uuid NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    locale text NOT NULL CHECK (locale ~ '^[A-Za-z]{2,8}(-[A-Za-z0-9]{1,8})*$'),
    is_target boolean NOT NULL DEFAULT false,
    sort_order integer NOT NULL DEFAULT 0,
    PRIMARY KEY (project_id, locale)
);

CREATE TABLE manual_role_grants (
    id uuid PRIMARY KEY,
    user_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    scope text NOT NULL CHECK (scope IN ('platform', 'project')),
    project_id uuid REFERENCES projects(id) ON DELETE CASCADE,
    role text NOT NULL CHECK (role IN ('platform_admin', 'platform_reviewer', 'member', 'reviewer', 'manager')),
    granted_by uuid REFERENCES users(id) ON DELETE SET NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    revoked_at timestamptz,
    revoked_by uuid REFERENCES users(id) ON DELETE SET NULL,
    CHECK (
        (scope = 'platform' AND project_id IS NULL AND role IN ('platform_admin', 'platform_reviewer'))
        OR
        (scope = 'project' AND project_id IS NOT NULL AND role IN ('member', 'reviewer', 'manager'))
    )
);

CREATE UNIQUE INDEX manual_role_grants_active_uq
    ON manual_role_grants (user_id, scope, COALESCE(project_id, '00000000-0000-0000-0000-000000000000'::uuid), role)
    WHERE revoked_at IS NULL;

CREATE TABLE permission_rules (
    id uuid PRIMARY KEY,
    scope text NOT NULL CHECK (scope IN ('platform', 'project')),
    project_id uuid REFERENCES projects(id) ON DELETE CASCADE,
    role text NOT NULL CHECK (role IN ('platform_reviewer', 'member', 'reviewer', 'manager')),
    conditions jsonb NOT NULL DEFAULT '[]'::jsonb CHECK (jsonb_typeof(conditions) = 'array'),
    enabled boolean NOT NULL DEFAULT true,
    version integer NOT NULL DEFAULT 1,
    created_by uuid REFERENCES users(id) ON DELETE SET NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    CHECK (
        (scope = 'platform' AND project_id IS NULL AND role = 'platform_reviewer')
        OR
        (scope = 'project' AND project_id IS NOT NULL AND role IN ('member', 'reviewer', 'manager'))
    )
);

CREATE INDEX permission_rules_scope_idx ON permission_rules (scope, project_id) WHERE enabled;

CREATE TABLE components (
    id uuid PRIMARY KEY,
    project_id uuid NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    name text NOT NULL CHECK (char_length(name) BETWEEN 1 AND 120),
    git_scheme text NOT NULL CHECK (git_scheme IN ('https', 'ssh')),
    git_host text NOT NULL CHECK (git_host ~ '^[a-z0-9]([a-z0-9.-]*[a-z0-9])?$' AND char_length(git_host) <= 253),
    git_port integer NOT NULL CHECK (git_port BETWEEN 1 AND 65535),
    git_path text NOT NULL CHECK (git_path LIKE '/%' AND char_length(git_path) BETWEEN 2 AND 1024),
    ssh_user text,
    branch text NOT NULL CHECK (char_length(branch) BETWEEN 1 AND 255),
    sync_enabled boolean NOT NULL DEFAULT true,
    resync_requested boolean NOT NULL DEFAULT false,
    created_by uuid REFERENCES users(id) ON DELETE SET NULL,
    archived_at timestamptz,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (id, project_id),
    CHECK (
        (git_scheme = 'https' AND ssh_user IS NULL)
        OR
        (git_scheme = 'ssh' AND ssh_user IS NOT NULL)
    )
);

CREATE UNIQUE INDEX components_project_name_uq
    ON components (project_id, name) WHERE archived_at IS NULL;

CREATE UNIQUE INDEX components_remote_branch_uq
    ON components (git_scheme, git_host, git_port, git_path, branch) WHERE archived_at IS NULL;

CREATE INDEX components_project_idx ON components (project_id) WHERE archived_at IS NULL;

CREATE TABLE component_credentials (
    component_id uuid PRIMARY KEY REFERENCES components(id) ON DELETE CASCADE,
    credential_type text NOT NULL CHECK (credential_type IN ('https_token', 'ssh_key')),
    credential_username text,
    ssh_public_key text,
    ssh_fingerprint text,
    created_by uuid REFERENCES users(id) ON DELETE SET NULL,
    updated_by uuid REFERENCES users(id) ON DELETE SET NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    last_used_at timestamptz,
    bound_origin text NOT NULL
        CHECK (char_length(bound_origin) BETWEEN 8 AND 2048)
);

CREATE TABLE component_credential_secrets (
    component_id uuid PRIMARY KEY REFERENCES components(id) ON DELETE CASCADE,
    ciphertext bytea NOT NULL,
    key_id text NOT NULL,
    updated_at timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE git_host_keys (
    id uuid PRIMARY KEY,
    host text NOT NULL CHECK (host ~ '^[a-z0-9]([a-z0-9.-]*[a-z0-9])?$'),
    port integer NOT NULL CHECK (port BETWEEN 1 AND 65535),
    key_type text NOT NULL,
    public_key text NOT NULL,
    fingerprint_sha256 text NOT NULL,
    confirmed_by uuid REFERENCES users(id) ON DELETE SET NULL,
    confirmed_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (host, port, key_type, fingerprint_sha256)
);

CREATE TABLE resource_groups (
    id uuid PRIMARY KEY,
    component_id uuid NOT NULL REFERENCES components(id) ON DELETE CASCADE,
    name text NOT NULL CHECK (char_length(name) BETWEEN 1 AND 120),
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (component_id, name)
);

CREATE TABLE resource_group_files (
    group_id uuid NOT NULL REFERENCES resource_groups(id) ON DELETE CASCADE,
    locale text NOT NULL CHECK (locale ~ '^[A-Za-z]{2,8}(-[A-Za-z0-9]{1,8})*$'),
    repo_path text NOT NULL CHECK (
        char_length(repo_path) BETWEEN 3 AND 1024
        AND repo_path !~ '(^/|//|\\|(^|/)\.\.?(/|$)|(^|/)\.git(/|$))'
        AND repo_path !~ '[\x00-\x1f]'
    ),
    PRIMARY KEY (group_id, locale)
);

CREATE TABLE units (
    id uuid PRIMARY KEY,
    resource_group_id uuid NOT NULL REFERENCES resource_groups(id) ON DELETE CASCADE,
    key text NOT NULL CHECK (char_length(key) BETWEEN 1 AND 1024),
    source_text text NOT NULL,
    source_hash bytea NOT NULL,
    source_type text NOT NULL DEFAULT 'string',
    status text NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'orphan')),
    preserve_space boolean NOT NULL DEFAULT false,
    orphaned_at timestamptz,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (resource_group_id, key)
);

CREATE INDEX units_group_status_idx ON units (resource_group_id, status);

CREATE TABLE unit_reference_texts (
    unit_id uuid NOT NULL REFERENCES units(id) ON DELETE CASCADE,
    locale text NOT NULL,
    text text NOT NULL,
    text_hash bytea NOT NULL,
    updated_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (unit_id, locale)
);

CREATE TABLE repo_baselines (
    unit_id uuid NOT NULL REFERENCES units(id) ON DELETE CASCADE,
    locale text NOT NULL,
    text text NOT NULL,
    text_hash bytea NOT NULL,
    blob_sha text NOT NULL,
    commit_sha text NOT NULL,
    fallback_hash bytea,
    observed_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (unit_id, locale)
);

CREATE TABLE rounds (
    id uuid PRIMARY KEY,
    unit_id uuid NOT NULL REFERENCES units(id) ON DELETE CASCADE,
    locale text NOT NULL,
    mode text NOT NULL CHECK (mode IN ('manual', 'vote')),
    state text NOT NULL CHECK (state IN ('open', 'manual_review', 'finalized', 'cancelled')),
    opened_at timestamptz NOT NULL DEFAULT now(),
    closes_at timestamptz,
    min_votes integer NOT NULL CHECK (min_votes BETWEEN 1 AND 1000),
    min_participants integer NOT NULL CHECK (min_participants BETWEEN 1 AND 10000),
    closed_at timestamptz,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    CHECK ((mode = 'manual' AND closes_at IS NULL) OR (mode = 'vote' AND closes_at IS NOT NULL))
);

CREATE UNIQUE INDEX rounds_one_active_uq
    ON rounds (unit_id, locale) WHERE state IN ('open', 'manual_review');

CREATE INDEX rounds_due_idx ON rounds (closes_at) WHERE state = 'open' AND mode = 'vote';

CREATE TABLE suggestions (
    id uuid PRIMARY KEY,
    round_id uuid NOT NULL REFERENCES rounds(id) ON DELETE CASCADE,
    author_id uuid NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    text text NOT NULL CHECK (char_length(text) BETWEEN 1 AND 20000),
    text_hash bytea NOT NULL,
    base_source_hash bytea NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    withdrawn_at timestamptz,
    invalidated_at timestamptz,
    invalidated_by uuid REFERENCES users(id) ON DELETE SET NULL,
    invalidation_reason text,
    UNIQUE (id, round_id)
);

CREATE INDEX suggestions_round_idx ON suggestions (round_id);

CREATE TABLE votes (
    round_id uuid NOT NULL REFERENCES rounds(id) ON DELETE CASCADE,
    voter_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    suggestion_id uuid NOT NULL,
    cast_at timestamptz NOT NULL DEFAULT now(),
    invalidated_at timestamptz,
    invalidated_by uuid REFERENCES users(id) ON DELETE SET NULL,
    invalidation_reason text,
    PRIMARY KEY (round_id, voter_id),
    FOREIGN KEY (suggestion_id, round_id) REFERENCES suggestions (id, round_id) ON DELETE CASCADE
);

CREATE INDEX votes_suggestion_idx ON votes (suggestion_id) WHERE invalidated_at IS NULL;

CREATE TABLE vote_events (
    id bigserial PRIMARY KEY,
    round_id uuid NOT NULL REFERENCES rounds(id) ON DELETE CASCADE,
    voter_id uuid NOT NULL,
    suggestion_id uuid,
    action text NOT NULL CHECK (action IN ('cast', 'switch', 'retract', 'invalidate', 'reinstate')),
    actor_id uuid,
    created_at timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX vote_events_round_idx ON vote_events (round_id, created_at);

CREATE TABLE finalizations (
    id uuid PRIMARY KEY,
    unit_id uuid NOT NULL REFERENCES units(id) ON DELETE CASCADE,
    locale text NOT NULL,
    round_id uuid REFERENCES rounds(id) ON DELETE SET NULL,
    suggestion_id uuid REFERENCES suggestions(id) ON DELETE SET NULL,
    text text NOT NULL CHECK (char_length(text) BETWEEN 1 AND 20000),
    text_hash bytea NOT NULL,
    base_source_hash bytea NOT NULL,
    base_repo_text_hash bytea,
    method text NOT NULL CHECK (method IN ('manual', 'vote')),
    decision_snapshot jsonb NOT NULL DEFAULT '{}'::jsonb,
    decided_by uuid REFERENCES users(id) ON DELETE SET NULL,
    override_of uuid REFERENCES finalizations(id) ON DELETE SET NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    superseded_at timestamptz,
    superseded_by uuid REFERENCES finalizations(id) ON DELETE SET NULL,
    revoked_at timestamptz,
    revoked_by uuid REFERENCES users(id) ON DELETE SET NULL,
    revoke_reason text,
    pushed_at timestamptz,
    pushed_commit_sha text
);

CREATE UNIQUE INDEX finalizations_active_uq
    ON finalizations (unit_id, locale) WHERE superseded_at IS NULL AND revoked_at IS NULL;

CREATE UNIQUE INDEX finalizations_round_uq
    ON finalizations (round_id) WHERE round_id IS NOT NULL;

CREATE INDEX finalizations_exportable_idx
    ON finalizations (unit_id, locale) WHERE superseded_at IS NULL AND revoked_at IS NULL AND pushed_at IS NULL;

CREATE TABLE sync_conflicts (
    id uuid PRIMARY KEY,
    unit_id uuid NOT NULL REFERENCES units(id) ON DELETE CASCADE,
    locale text NOT NULL,
    finalization_id uuid NOT NULL REFERENCES finalizations(id) ON DELETE CASCADE,
    expected_text_hash bytea,
    observed_text_hash bytea,
    observed_text text,
    commit_sha text,
    created_at timestamptz NOT NULL DEFAULT now(),
    resolved_at timestamptz,
    resolved_by uuid REFERENCES users(id) ON DELETE SET NULL,
    resolution text CHECK (resolution IS NULL OR resolution IN ('accept_repo', 'reapply_final'))
);

CREATE UNIQUE INDEX sync_conflicts_active_uq
    ON sync_conflicts (unit_id, locale) WHERE resolved_at IS NULL;

CREATE TABLE sync_runs (
    id uuid PRIMARY KEY,
    component_id uuid NOT NULL REFERENCES components(id) ON DELETE CASCADE,
    trigger text NOT NULL CHECK (trigger IN ('manual', 'export', 'periodic')),
    requested_by uuid REFERENCES users(id) ON DELETE SET NULL,
    status text NOT NULL CHECK (status IN ('queued', 'running', 'succeeded', 'failed', 'conflict')),
    phase text,
    message text,
    files_scanned integer NOT NULL DEFAULT 0,
    units_updated integer NOT NULL DEFAULT 0,
    finals_pushed integer NOT NULL DEFAULT 0,
    base_commit_sha text,
    pushed_commit_sha text,
    error_code text,
    created_at timestamptz NOT NULL DEFAULT now(),
    started_at timestamptz,
    finished_at timestamptz,
    updated_at timestamptz NOT NULL DEFAULT now()
);

CREATE UNIQUE INDEX sync_runs_one_active_uq
    ON sync_runs (component_id) WHERE status IN ('queued', 'running');

CREATE INDEX sync_runs_component_idx ON sync_runs (component_id, created_at DESC);

CREATE TABLE jobs (
    id uuid PRIMARY KEY,
    kind text NOT NULL,
    dedupe_key text NOT NULL,
    payload jsonb NOT NULL DEFAULT '{}'::jsonb,
    status text NOT NULL DEFAULT 'queued' CHECK (status IN ('queued', 'running', 'done', 'failed')),
    run_at timestamptz NOT NULL DEFAULT now(),
    attempts integer NOT NULL DEFAULT 0,
    max_attempts integer NOT NULL DEFAULT 5,
    locked_by text,
    lease_until timestamptz,
    last_error text,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now()
);

CREATE UNIQUE INDEX jobs_active_dedupe_uq
    ON jobs (kind, dedupe_key) WHERE status IN ('queued', 'running');

CREATE INDEX jobs_claim_idx ON jobs (run_at) WHERE status = 'queued';

CREATE TABLE parser_jobs (
    id uuid PRIMARY KEY,
    kind text NOT NULL CHECK (kind IN ('extract', 'render')),
    payload jsonb NOT NULL DEFAULT '{}'::jsonb,
    input bytea NOT NULL CHECK (octet_length(input) <= 2097152),
    status text NOT NULL DEFAULT 'queued' CHECK (status IN ('queued', 'running', 'done', 'failed')),
    result jsonb,
    output bytea,
    error jsonb,
    attempts integer NOT NULL DEFAULT 0,
    locked_by text,
    lease_until timestamptz,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    finished_at timestamptz
);

CREATE INDEX parser_jobs_claim_idx ON parser_jobs (created_at) WHERE status IN ('queued', 'running');

CREATE TABLE glossary_terms (
    id uuid PRIMARY KEY,
    project_id uuid NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    source_term text NOT NULL CHECK (char_length(source_term) BETWEEN 1 AND 500),
    case_sensitive boolean NOT NULL DEFAULT false,
    do_not_translate boolean NOT NULL DEFAULT false,
    note text NOT NULL DEFAULT '' CHECK (char_length(note) <= 4000),
    created_by uuid REFERENCES users(id) ON DELETE SET NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now()
);

CREATE UNIQUE INDEX glossary_terms_project_term_uq
    ON glossary_terms (project_id, lower(source_term));

CREATE TABLE glossary_translations (
    term_id uuid NOT NULL REFERENCES glossary_terms(id) ON DELETE CASCADE,
    locale text NOT NULL,
    translation text NOT NULL CHECK (char_length(translation) BETWEEN 1 AND 500),
    note text NOT NULL DEFAULT '' CHECK (char_length(note) <= 2000),
    updated_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (term_id, locale)
);

CREATE TABLE announcements (
    id uuid PRIMARY KEY,
    scope text NOT NULL CHECK (scope IN ('global', 'project', 'component')),
    project_id uuid REFERENCES projects(id) ON DELETE CASCADE,
    component_id uuid,
    title text NOT NULL CHECK (char_length(title) BETWEEN 1 AND 200),
    body text NOT NULL CHECK (char_length(body) BETWEEN 1 AND 20000),
    pinned boolean NOT NULL DEFAULT false,
    published_at timestamptz NOT NULL DEFAULT now(),
    expires_at timestamptz,
    archived_at timestamptz,
    created_by uuid REFERENCES users(id) ON DELETE SET NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    CHECK (
        (scope = 'global' AND project_id IS NULL AND component_id IS NULL)
        OR (scope = 'project' AND project_id IS NOT NULL AND component_id IS NULL)
        OR (scope = 'component' AND project_id IS NOT NULL AND component_id IS NOT NULL)
    ),
    FOREIGN KEY (component_id, project_id) REFERENCES components (id, project_id) ON DELETE CASCADE
);

CREATE INDEX announcements_active_idx ON announcements (scope, project_id, component_id, pinned DESC, published_at DESC)
    WHERE archived_at IS NULL;

CREATE TABLE idempotency_keys (
    user_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    route text NOT NULL,
    key text NOT NULL CHECK (char_length(key) BETWEEN 8 AND 200),
    request_hash bytea NOT NULL,
    status_code integer NOT NULL,
    resource_id uuid,
    created_at timestamptz NOT NULL DEFAULT now(),
    expires_at timestamptz NOT NULL,
    PRIMARY KEY (user_id, route, key)
);

CREATE TABLE rate_limits (
    bucket text NOT NULL,
    window_start timestamptz NOT NULL,
    count integer NOT NULL,
    PRIMARY KEY (bucket, window_start)
);

CREATE INDEX rate_limits_window_idx ON rate_limits (window_start);

CREATE TABLE audit_events (
    id bigserial PRIMARY KEY,
    occurred_at timestamptz NOT NULL DEFAULT now(),
    actor_user_id uuid,
    action text NOT NULL,
    target_type text NOT NULL,
    target_id text NOT NULL,
    outcome text NOT NULL DEFAULT 'ok',
    metadata jsonb NOT NULL DEFAULT '{}'::jsonb,
    request_id text,
    ip_hash bytea
);

CREATE INDEX audit_events_target_idx ON audit_events (target_type, target_id, occurred_at DESC);
CREATE INDEX audit_events_actor_idx ON audit_events (actor_user_id, occurred_at DESC);

REVOKE ALL ON ALL TABLES IN SCHEMA public FROM PUBLIC;
REVOKE ALL ON ALL SEQUENCES IN SCHEMA public FROM PUBLIC;

DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'pt_web') THEN
        EXECUTE 'GRANT USAGE ON SCHEMA public TO pt_web';
        EXECUTE 'GRANT SELECT, INSERT, UPDATE ON TABLE
                 public.users,
                 public.projects,
                 public.manual_role_grants,
                 public.permission_rules,
                 public.components,
                 public.git_host_keys,
                 public.resource_groups,
                 public.rounds,
                 public.suggestions,
                 public.vote_events,
                 public.finalizations,
                 public.sync_conflicts,
                 public.announcements TO pt_web';
        EXECUTE 'GRANT SELECT, INSERT, UPDATE, DELETE ON TABLE
                 public.github_org_memberships,
                 public.github_team_memberships,
                 public.github_oauth_credentials,
                 public.oauth_login_attempts,
                 public.sessions,
                 public.project_locales,
                 public.component_credentials,
                 public.resource_group_files,
                 public.votes,
                 public.glossary_terms,
                 public.glossary_translations,
                 public.idempotency_keys,
                 public.rate_limits TO pt_web';
        EXECUTE 'GRANT SELECT, INSERT ON TABLE
                 public.sync_runs,
                 public.jobs TO pt_web';
        EXECUTE 'GRANT SELECT ON TABLE
                 public.units,
                 public.unit_reference_texts,
                 public.repo_baselines TO pt_web';
        EXECUTE 'GRANT UPDATE (updated_at) ON TABLE public.units TO pt_web';
        EXECUTE 'GRANT INSERT, UPDATE, DELETE ON TABLE public.component_credential_secrets TO pt_web';
        EXECUTE 'GRANT SELECT (component_id) ON TABLE public.component_credential_secrets TO pt_web';
        EXECUTE 'GRANT SELECT, INSERT ON TABLE public.audit_events TO pt_web';
        EXECUTE 'GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA public TO pt_web';
    END IF;

    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'pt_sync') THEN
        EXECUTE 'GRANT USAGE ON SCHEMA public TO pt_sync';
        EXECUTE 'GRANT SELECT ON TABLE
                 public.projects,
                 public.project_locales,
                 public.git_host_keys,
                 public.resource_groups,
                 public.resource_group_files,
                 public.votes,
                 public.component_credential_secrets TO pt_sync';
        EXECUTE 'GRANT SELECT, UPDATE ON TABLE
                 public.components,
                 public.component_credentials,
                 public.rounds,
                 public.suggestions TO pt_sync';
        EXECUTE 'GRANT SELECT, INSERT, UPDATE ON TABLE
                 public.units,
                 public.unit_reference_texts,
                 public.repo_baselines,
                 public.finalizations,
                 public.sync_conflicts,
                 public.sync_runs,
                 public.jobs TO pt_sync';
        EXECUTE 'GRANT DELETE ON TABLE
                 public.unit_reference_texts,
                 public.repo_baselines TO pt_sync';
        EXECUTE 'GRANT SELECT, INSERT, DELETE ON TABLE public.parser_jobs TO pt_sync';
        EXECUTE 'GRANT INSERT ON TABLE public.audit_events TO pt_sync';
        EXECUTE 'GRANT USAGE, SELECT ON SEQUENCE public.audit_events_id_seq TO pt_sync';
    END IF;

    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'pt_parser') THEN
        EXECUTE 'GRANT USAGE ON SCHEMA public TO pt_parser';
        EXECUTE 'GRANT SELECT, UPDATE ON TABLE public.parser_jobs TO pt_parser';
    END IF;
END $$;
