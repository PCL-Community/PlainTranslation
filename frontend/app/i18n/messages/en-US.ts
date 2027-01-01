import type { zhCN } from './zh-CN'

type DeepString<T> = {
  readonly [K in keyof T]: T[K] extends string ? string : DeepString<T[K]>
}

export const enUS: DeepString<typeof zhCN> = {
  app: {
    title: 'PlainTranslation',
    subtitle: 'XAML translation'
  },
  common: {
    cancel: 'Cancel',
    retry: 'Retry',
    refresh: 'Refresh',
    backToProject: 'Back to project',
    backToProjects: 'Back to projects',
    switchLanguage: 'Switch interface language',
    itemCount: '{count} total',
    copyFailed: 'Copy failed. Select the text and copy it manually.'
  },
  nav: {
    projects: 'Projects',
    announcements: 'Announcements',
    admin: 'Platform admin',
    logout: 'Sign out',
    notLoggedIn: 'Not signed in'
  },
  status: {
    all: 'All statuses',
    untranslated: 'Untranslated',
    open: 'Collecting suggestions',
    repoPublished: 'Repository translation',
    pendingPush: 'Pending push',
    inSync: 'In sync',
    staleSource: 'Source changed',
    conflict: 'Sync conflict',
    orphan: 'Orphaned'
  },
  roles: {
    platformAdmin: 'Platform admin',
    platformReviewer: 'Platform reviewer',
    member: 'Project member',
    reviewer: 'Project reviewer',
    manager: 'Project manager'
  },
  finalizeModes: {
    manual: 'Manual review',
    vote: 'Automatic vote-based finalization'
  },
  visibility: {
    authenticated: 'Visible to signed-in users',
    restricted: 'Restricted project'
  },
  scopes: {
    global: 'Site announcement',
    project: 'Project announcement',
    component: 'Component announcement'
  },
  syncStatus: {
    queued: 'Queued',
    running: 'Syncing',
    succeeded: 'Succeeded',
    failed: 'Failed',
    conflict: 'Conflict',
    none: 'Not synced'
  },
  conditions: {
    types: {
      accountAgeDays: 'Account age (days)',
      emailDomain: 'Email domain',
      githubOrg: 'GitHub organization',
      githubTeam: 'GitHub team'
    },
    unknown: 'Unknown condition',
    summaries: {
      accountAgeDays: 'GitHub account is at least {days} days old',
      emailDomainExact: 'Verified primary email domain equals {domain}',
      emailDomainSubdomains: 'Verified primary email domain is {domain} or a subdomain',
      githubOrg: 'Member of GitHub organization (numeric ID: {id})',
      githubTeam: 'Member of GitHub team (numeric ID: {id})'
    },
    builder: {
      empty: 'No conditions yet. Add at least one condition; multiple conditions are combined with AND.',
      remove: 'Remove condition',
      daysUnit: 'days',
      exampleDays: 'e.g. 180',
      matchMode: 'Match mode',
      exact: 'Equals this domain',
      subdomains: 'Equals this domain or a subdomain',
      orgIdPlaceholder: 'GitHub organization numeric ID',
      teamIdPlaceholder: 'GitHub team numeric ID',
      add: 'Add condition'
    }
  },
  login: {
    subtitle: 'Translation collaboration for WPF / Avalonia ResourceDictionary files',
    errorTitle: 'Sign-in incomplete',
    notConfiguredTitle: 'GitHub sign-in is not configured',
    notConfiguredDescription: 'Ask a platform admin to configure the GitHub OAuth App.',
    githubButton: 'Sign in with GitHub',
    hint: 'Sign-in is only available through GitHub. After signing in, you can browse projects, submit translation suggestions, and vote. Review and management permissions are granted by project rules or administrators.',
    footer: 'Finalized translations are committed directly to the component’s configured Git branch by the sync worker.',
    errors: {
      github_not_configured: 'GitHub OAuth is not configured.',
      oauth_denied: 'GitHub authorization was canceled.',
      oauth_failed: 'The GitHub OAuth request is invalid. Try again.',
      oauth_exchange_failed: 'Could not exchange the GitHub authorization code. Sign in again.',
      identity_failed: 'Could not read your GitHub identity. Try again.',
      state_failed: 'The sign-in state check failed or expired. Start sign-in again.',
      default: 'Something went wrong during sign-in. Try again.'
    }
  },
  projects: {
    title: 'Projects',
    new: 'New project',
    loadErrorTitle: 'Could not load projects',
    emptyTitle: 'No accessible projects',
    emptyDescription: 'Platform admins can create projects and add components. Other users can submit suggestions and vote in projects.',
    createFirst: 'Create the first project',
    openAria: 'Open project',
    noDescription: 'No project description',
    sourceLocale: 'Source language',
    referenceLocale: 'Reference',
    targetLocales: 'Target languages',
    canManage: 'Can manage',
    canReview: 'Can review',
    enter: 'Open project',
    modal: {
      title: 'New project',
      description: 'Projects configure the shared glossary, languages, and finalization policy. Each component is bound to one Git repository.',
      name: 'Project name',
      namePlaceholder: 'e.g. PlainTool',
      descriptionLabel: 'Description',
      descriptionPlaceholder: 'Project purpose, repository scope, etc.',
      visibility: 'Visibility',
      finalizeMode: 'Finalization mode',
      sourceLocale: 'Source language',
      sourceLocaleHint: 'BCP 47, e.g. en-US',
      referenceLocale: 'Reference language',
      referenceLocaleHint: 'Optional; must differ from the source language',
      targetLocales: 'Target languages',
      targetLocalesHint: 'Comma-separated, e.g. zh-CN, ja-JP',
      minVotes: 'Minimum votes',
      minParticipants: 'Minimum participants',
      voteDuration: 'Voting duration (hours)',
      syncInterval: 'Scheduled sync interval (minutes)',
      create: 'Create project'
    },
    options: {
      visibility: {
        authenticated: 'Visible to all signed-in users',
        restricted: 'Restricted project (rules or grants)'
      },
      finalize: {
        manual: 'Manual review',
        vote: 'Automatic vote-based finalization'
      }
    },
    validation: {
      name: 'Enter a project name.',
      targetLocales: 'Enter at least one target language.'
    },
    toast: {
      created: 'Project created'
    }
  },
  project: {
    titleFallback: 'Project',
    settings: 'Project settings',
    loadErrorTitle: 'Could not load project',
    noDescription: 'No project description',
    sourceLocale: 'Source language',
    referenceLocale: 'Reference language',
    targetLocales: 'Target languages',
    voteThreshold: 'Vote threshold: minimum votes for the top suggestion: {minVotes}; minimum participants: {minParticipants}; {hours}-hour voting window. Ties or unmet thresholds go to manual review.',
    glossary: 'Glossary',
    announcements: 'Announcements',
    components: {
      title: 'Components',
      description: 'Each component is bound to one Git repository and branch, and maps ResourceDictionary files within the component.',
      add: 'Add component',
      emptyTitle: 'No components',
      emptyDescription: 'Add a component and bind a Git repository, then configure resource groups and file mappings to sync source text for the first time.',
      addFirst: 'Add the first component',
      syncEnabled: 'Sync enabled',
      syncPaused: 'Sync paused',
      credentialSsh: 'SSH key',
      credentialHttps: 'HTTPS credential',
      credentialMissing: 'No credential',
      branch: 'Branch: {branch}',
      detail: 'Component details',
      translate: 'Translate'
    },
    announcementsSection: {
      title: 'Project and component announcements',
      description: 'Announcement text is shown as plain text and is visible only to users who can access the project.',
      publish: 'Publish announcement',
      empty: 'No project or component announcements.'
    },
    announcement: {
      pinned: 'Pinned',
      edit: 'Edit announcement',
      archive: 'Archive announcement',
      publishedAt: 'Published {date}',
      expiresAt: 'Expires {date}',
      archiveConfirm: 'Archive announcement “{title}”?',
      archived: 'Announcement archived',
      archiveFailed: 'Archive failed'
    },
    componentModal: {
      title: 'Add component',
      description: 'Each component maps to one remote Git repository and one target branch.',
      name: 'Component name',
      namePlaceholder: 'e.g. Main app',
      remoteUrl: 'Remote Git URL',
      remoteUrlHint: 'Supports https://, ssh://, or git@host:path',
      remoteUrlPlaceholder: 'https://github.com/owner/repo.git',
      branch: 'Branch',
      branchPlaceholder: 'main',
      syncEnabled: 'Enable sync',
      create: 'Create component',
      validation: 'Enter the component name, remote Git URL, and branch.',
      created: 'Component created'
    }
  },
  glossary: {
    title: 'Project glossary',
    add: 'Add term',
    loadErrorTitle: 'Could not load glossary',
    intro: 'The shared glossary is used by all components in the project. The translation workbench matches terms in the source text and shows target-language translations. Terms are hints only and never rewrite translations automatically.',
    columns: {
      sourceTerm: 'Source term',
      translations: 'Suggested translations',
      note: 'Note'
    },
    noTranslations: 'No translations',
    caseSensitive: 'Case-sensitive',
    doNotTranslate: 'Do not translate',
    edit: 'Edit term',
    delete: 'Delete term',
    empty: 'No terms yet. Reviewers can add terms and maintain suggested translations for each language.',
    modal: {
      editTitle: 'Edit term',
      createTitle: 'Add term',
      description: 'The shared glossary is used by all components in the project.',
      sourceTerm: 'Source term',
      sourceTermPlaceholder: 'e.g. Workspace',
      caseSensitive: 'Case-sensitive',
      doNotTranslate: 'Do not translate (keep source text)',
      note: 'Term note',
      notePlaceholder: 'Optional usage or context note',
      translations: 'Suggested translations by language',
      translationPlaceholder: '{locale} translation (optional)',
      save: 'Save changes',
      create: 'Create term'
    },
    validation: {
      sourceTerm: 'Source term is required.'
    },
    toast: {
      updated: 'Term updated',
      created: 'Term created',
      deleted: 'Term deleted',
      deleteFailed: 'Delete failed'
    },
    deleteConfirm: 'Delete term “{term}”?'
  },
  settings: {
    title: 'Project settings',
    loadErrorTitle: 'Could not load project settings',
    readOnlyTitle: 'Only project managers can change settings',
    readOnlyDescription: 'You can view this page, but the server will reject changes to settings, rules, and grants.',
    basic: {
      title: 'General settings and finalization policy',
      description: 'Configure project languages, visibility, voting thresholds, and sync interval. The source language cannot be changed after creation.'
    },
    fields: {
      name: 'Project name',
      visibility: 'Visibility',
      description: 'Description',
      sourceLocale: 'Source language',
      sourceLocaleHint: 'Cannot be changed',
      referenceLocale: 'Reference language',
      referenceLocaleHint: 'Must differ from the source language; leave empty to keep unchanged',
      targetLocales: 'Target languages',
      targetLocalesHint: 'Comma-separated',
      finalizeMode: 'Finalization mode',
      minVotes: 'Minimum votes',
      minParticipants: 'Minimum participants',
      voteDuration: 'Voting duration (hours)',
      syncInterval: 'Scheduled sync interval (minutes)'
    },
    save: 'Save project settings',
    rules: {
      title: 'Project permission rules',
      description: 'Automatically grant project member, reviewer, or manager roles based on GitHub attributes. Multiple conditions are combined with AND. Manual grants are not affected when a rule is revoked.',
      empty: 'No project rules.',
      enabled: 'Enabled',
      disabled: 'Disabled',
      enable: 'Enable',
      disable: 'Disable',
      newTitle: 'New project rule',
      role: 'Grant role',
      create: 'Create rule',
      roleOptions: {
        member: 'Project member (can access restricted projects)',
        reviewer: 'Project reviewer (can finalize and manage glossary)',
        manager: 'Project manager (can manage components, sync, and rules)'
      }
    },
    grants: {
      title: 'Manual project grants',
      description: 'Manually grant project member, reviewer, or manager roles. Project rules cannot grant platform admin and cannot bypass platform-level rules.',
      empty: 'No manual grants.',
      userId: 'User ID: {id}',
      grantedAt: 'Granted {date}',
      revoke: 'Revoke',
      userIdLabel: 'User ID (UUID)',
      userIdHint: 'Generated after the user first signs in with GitHub; visible in Platform admin',
      role: 'Project role',
      grant: 'Grant'
    },
    validation: {
      nameAndTargets: 'Project name and target languages are required.'
    },
    toast: {
      saved: 'Project settings saved',
      ruleConditionRequired: 'Add at least one rule condition',
      ruleCreated: 'Project rule created',
      ruleCreateFailed: 'Could not create rule',
      ruleDisabled: 'Rule disabled',
      ruleEnabled: 'Rule enabled',
      ruleUpdateFailed: 'Could not update rule',
      userIdRequired: 'Enter a user UUID',
      grantCreated: 'Manual grant created',
      grantFailed: 'Grant failed',
      grantRevoked: 'Grant revoked',
      grantRevokeFailed: 'Revoke failed'
    },
    revokeConfirm: 'Revoke the {role} grant for @{login}?'
  },
  announcements: {
    title: 'Announcements',
    publishGlobal: 'Publish site announcement',
    loadErrorTitle: 'Could not load announcements',
    empty: 'No active announcements.',
    edit: 'Edit announcement',
    archive: 'Archive announcement',
    publishedAt: 'Published {date}',
    expiresAt: 'Expires {date}',
    pinned: 'Pinned',
    archiveConfirm: 'Archive announcement “{title}”?',
    archived: 'Announcement archived',
    archiveFailed: 'Archive failed'
  },
  projectAnnouncements: {
    title: 'Project announcements',
    publish: 'Publish announcement',
    loadErrorTitle: 'Could not load announcements',
    empty: 'No project or component announcements.'
  },
  announcementModal: {
    editTitle: 'Edit announcement',
    createTitle: 'Publish announcement',
    editDescription: 'Change the title, body, and pinned state.',
    createDescription: 'Scope: {scope}. The body is shown as plain text.',
    title: 'Title',
    titlePlaceholder: 'Announcement title',
    body: 'Body (plain text, line breaks preserved)',
    bodyPlaceholder: 'Announcement text',
    publishAt: 'Publish time (optional; leave empty to publish now)',
    expiresAt: 'Expiration time (optional)',
    pinned: 'Pin announcement',
    save: 'Save changes',
    publish: 'Publish announcement',
    validation: 'Title and body are required.',
    missingProject: 'Missing project ID.',
    missingComponent: 'Missing component ID.',
    toast: {
      updated: 'Announcement updated',
      created: 'Announcement published'
    }
  },
  component: {
    titleFallback: 'Component details',
    translate: 'Translate',
    loadErrorTitle: 'Could not load component',
    notFound: 'The component does not exist or you do not have access.',
    syncEnabled: 'Sync enabled',
    syncPaused: 'Sync paused',
    credentialSsh: 'SSH key',
    credentialHttps: 'HTTPS credential',
    credentialMissing: 'No credential',
    resyncQueued: 'Resync queued',
    branch: 'Branch: {branch}',
    updatedAt: 'Last updated: {date}',
    syncNow: 'Sync now',
    pauseSync: 'Pause sync',
    resumeSync: 'Resume sync',
    credentials: {
      title: 'Repository credentials',
      description: 'Credentials are encrypted on the server and never returned in plain text after saving. You can import a public repository without credentials; writing translations requires a credential with write access.',
      username: 'Username: {username}',
      updatedAt: 'Updated {date}',
      lastUsedAt: 'Last used {date}',
      fingerprint: 'Fingerprint: {fingerprint}',
      copySsh: 'Copy SSH public key',
      sshHint: 'Add this public key as a Deploy Key with write access, and pin the SSH host’s known_hosts key in Platform admin.',
      usernameLabel: 'Username',
      usernamePlaceholder: 'x-access-token',
      tokenLabel: 'Token / password',
      tokenHint: 'Never shown in plain text',
      tokenPlaceholder: 'GitHub fine-grained PAT or Git password',
      saveHttps: 'Save HTTPS credential',
      regenerateSsh: 'Regenerate Ed25519 SSH key',
      regenerateHint: 'After regenerating, add the new public key to the repository and remove the old key.'
    },
    groups: {
      title: 'Resource groups and file mappings',
      description: 'Each resource group explicitly maps the source language, reference language, and each target language to a repository-relative path instead of guessing from names.',
      add: 'Add resource group',
      empty: 'No resource groups. Each resource group must map at least the source language file; missing target-language files are generated from the source file on first export.',
      edit: 'Edit resource group'
    },
    syncRuns: {
      title: 'Sync history',
      empty: 'No sync runs yet. Click “Sync now” or wait for a scheduled sync.',
      phase: 'Phase: {phase}',
      filesScanned: 'Files scanned {count}',
      unitsUpdated: 'Units updated {count}',
      finalsPushed: 'Finalizations pushed {count}',
      commit: 'Commit: {sha}',
      errorCode: 'Error code: {code}'
    },
    conflicts: {
      title: 'Sync conflicts',
      description: 'If a node in the repository is changed externally after a platform finalization, the system will not overwrite it automatically. A reviewer must accept the repository version or reapply the platform version.',
      empty: 'No unresolved conflicts.',
      detectedAt: 'Detected {date}',
      platformText: 'Platform translation pending push',
      repoText: 'Current repository content',
      missingNode: '(file or node no longer exists)',
      acceptRepo: 'Accept repository version',
      reapplyFinal: 'Reapply platform version',
      remoteCommit: 'Remote commit {sha}'
    },
    announcements: {
      title: 'Component announcements',
      description: 'Announcements for this component only. They appear in the translation workbench and on the project announcements page.',
      publish: 'Publish component announcement',
      empty: 'No component announcements.'
    },
    groupModal: {
      editTitle: 'Edit resource group',
      createTitle: 'New resource group',
      description: 'Explicitly map each language to one ResourceDictionary file path in the repository.',
      name: 'Resource group name',
      namePlaceholder: 'e.g. Strings',
      files: 'Languages and repository file paths',
      addLanguage: 'Add language',
      language: 'Language',
      repoPath: 'Repository-relative path',
      repoPathHint: 'Do not start with / and do not include ..',
      repoPathPlaceholder: 'Resources/Strings.zh-CN.xaml',
      removeLanguage: 'Remove language mapping',
      save: 'Save resource group',
      create: 'Create resource group'
    },
    validation: {
      groupName: 'Enter a resource group name.',
      groupFiles: 'Configure at least one language file mapping, including the source language.',
      credentials: 'Enter a username and token.'
    },
    toast: {
      syncCoalesced: 'Sync job merged and queued',
      syncQueued: 'Sync job queued',
      syncQueuedDescription: 'The sync worker will fetch and process pending finalizations in the background. Refresh later to see the result.',
      syncFailed: 'Could not start sync',
      syncPaused: 'Sync paused',
      syncResumed: 'Sync resumed',
      syncToggleFailed: 'Could not update sync setting',
      credentialSaved: 'HTTPS credential saved and encrypted',
      sshGenerated: 'SSH key generated',
      sshGeneratedDescription: 'Copy the public key and add it as a Deploy Key with write access.',
      groupUpdated: 'Resource group updated',
      groupCreated: 'Resource group created',
      conflictAccepted: 'Repository version accepted',
      conflictReapplied: 'Platform version reapplied; export queued',
      conflictFailed: 'Could not resolve conflict',
      sshCopied: 'SSH public key copied'
    },
    conflictConfirm: 'Run “{action}” for {key} ({locale})?',
    conflictActions: {
      acceptRepo: 'Accept repository version (revoke pending platform finalization)',
      reapplyFinal: 'Reapply platform version (resubmit finalization based on current repository content)'
    },
    triggers: {
      manual: 'Manual',
      export: 'Finalization export',
      periodic: 'Scheduled'
    },
    localeOptions: {
      source: 'Source language',
      reference: 'Reference language',
      target: 'Target language'
    }
  },
  translate: {
    page: {
      title: 'Translation workbench',
      backComponentTitle: 'Back to component details',
      component: 'Component details',
      backProjectTitle: 'Back to project',
      project: 'Project'
    },
    toolbar: {
      targetLocale: 'Target language',
      searchPlaceholder: 'Search key or source text',
      searchAria: 'Search units',
      clearSearch: 'Clear search',
      clearFilters: 'Clear filters',
      prev: 'Previous unit',
      next: 'Next unit'
    },
    errors: {
      initTitle: 'Could not open translation workbench',
      detailTitle: 'Could not load unit',
      backToList: 'Back to list',
      componentNotFound: 'The component does not exist or you do not have access.',
      noTargetLocales: 'The project has no target languages configured.',
      unitNotInComponent: 'The unit does not belong to this component.'
    },
    empty: {
      title: 'Select a unit from the list to start translating',
      description: 'The workbench shows the source text, reference language, suggestions, and votes together. Press Ctrl/⌘ + Enter to submit and continue.'
    },
    header: {
      preserveSpace: 'Preserve whitespace',
      sourceLocale: 'Source: {locale}',
      referenceLocale: 'Reference: {locale}',
      resourceGroup: 'Resource group: {id}',
      lastPushed: 'Last pushed: {date}',
      commit: 'Commit: {sha}',
      backToList: 'Back to unit list'
    },
    list: {
      title: 'Units',
      loaded: '{count} loaded',
      refresh: 'Refresh list',
      refreshTitle: 'Refresh the current filter results',
      empty: 'No units match the current filters.',
      loadMore: 'Load more',
      allLoaded: 'All matching units loaded',
      offFilter: 'No longer matches the current filter',
      current: 'Current unit'
    },
    filter: {
      title: 'Filter by status',
      retry: 'Retry',
      countsHint: 'Counts load when the filter menu opens.',
      button: 'Filter',
      buttonWithStatus: 'Filter: {status}'
    },
    source: {
      title: 'Source text'
    },
    reference: {
      title: 'Reference language',
      empty: 'No reference translation is available for this project or resource group.',
      sources: {
        platformFinal: 'Platform finalization',
        referenceFile: 'Repository reference file',
        repository: 'Repository translation'
      }
    },
    glossary: {
      title: 'Matched terms',
      doNotTranslate: 'Do not translate',
      caseSensitive: 'Case-sensitive',
      insertTitle: 'Insert “{text}” at the cursor',
      noTranslation: 'No {locale} term translation',
      otherTranslation: '{locale}: {translation}'
    },
    history: {
      title: 'Finalization history',
      current: 'Current version',
      revoked: 'Revoked',
      superseded: 'Superseded',
      stale: 'Source changed',
      methodVote: 'Vote-based',
      methodManual: 'Manual',
      revokeReason: 'Revocation reason: {reason}'
    },
    conflict: {
      title: 'Sync conflict',
      waiting: 'Waiting for sync worker confirmation',
      platformFinal: 'Platform finalization',
      repoCurrent: 'Current repository content',
      missingNode: '(file or node no longer exists)',
      acceptRepo: 'Accept repository version',
      reapplyFinal: 'Reapply platform version',
      reviewerOnly: 'A reviewer must resolve this conflict. If the sync worker has not written a conflict record yet, refresh the page or wait for the next sync to finish.'
    },
    announcements: {
      title: 'Project and component announcements',
      pinned: 'Pinned',
      dismiss: 'Dismiss announcement: {title}'
    },
    target: {
      title: 'Target language and suggestions',
      immutableHint: 'Suggestions cannot be edited after submission',
      newSuggestion: 'Submit a new translation suggestion',
      firstSuggestion: 'Submit the first suggestion',
      preserveSpaceHint: 'xml:space="preserve" is not enabled; only single-line text and single internal spaces are allowed.',
      placeholder: 'Enter plain-text translation without XAML tags or markup extensions',
      helpRound: 'Suggestions enter the current round after submission and cannot be edited. Withdraw and resubmit to change one.',
      helpRoundVote: 'Submitting opens a {hours}-hour voting round (minimum votes for the top suggestion: {minVotes}; minimum participants: {minParticipants}).',
      helpRoundManual: 'Submitting opens a manual review round. A reviewer selects the final translation from the suggestions.',
      charCount: '{count} / 20000 characters',
      shortcutContinue: 'Ctrl/⌘ + Enter to submit and continue',
      shortcutStay: 'Ctrl/⌘ + Shift + Enter to submit',
      submit: 'Submit',
      submitContinue: 'Submit and continue',
      submitTitle: 'Submit the suggestion and stay on this unit (Ctrl/⌘ + Shift + Enter)',
      submitContinueTitle: 'Submit the suggestion and move to the next unit in the current filter (Ctrl/⌘ + Enter)',
      cannotSubmitTitle: 'Cannot submit a suggestion',
      cannotSubmitDescription: 'You cannot submit a suggestion: you lack suggestion permission, the round is closed, or the project does not enable this target language.',
      sourceMissingTitle: 'Source text no longer exists',
      sourceMissingDescription: 'This unit was deleted or renamed in the source file. You can view its history but cannot submit suggestions or finalize it.',
      repoCurrent: 'Current repository translation',
      repoFallback: 'The repository file currently contains only source-text fallback; no official translation exists yet.',
      repoEmpty: 'The repository has no official translation for this unit yet.',
      platformFinal: 'Platform finalization',
      finalMethodVote: 'Vote-based',
      finalMethodManual: 'Manual',
      finalStale: 'Source changed',
      finalPushed: 'Pushed',
      finalPendingPush: 'Pending push',
      finalizedAt: 'Finalized on {date}',
      pushedAt: 'Pushed on {date}',
      revokeFinal: 'Revoke finalization',
      noFinal: 'No platform finalization yet.'
    },
    validation: {
      tooLong: 'Translation cannot exceed 20000 characters.',
      invalidChars: 'Translation contains characters that cannot be stored in XAML.',
      whitespace: 'Whitespace preservation is not enabled for this unit: only single-line text is allowed, and spaces may appear only between words without consecutive spaces.'
    },
    round: {
      title: 'Suggestions in this round',
      modeVote: 'Vote-based finalization',
      modeManual: 'Manual finalization',
      stateOpen: 'Open',
      stateManualReview: 'Manual review',
      closesAt: 'Closes {date}',
      minVotes: 'Minimum votes for the top suggestion: {count}',
      minParticipants: 'Minimum participants: {count} ({current} so far)',
      manualReviewTitle: 'Round closed; waiting for review',
      manualReviewDescription: 'There is a tie or the vote threshold was not met. A reviewer can finalize any suggestion directly.',
      votingClosedTitle: 'Voting time is over',
      votingClosedDescription: 'Waiting for the sync worker to settle this round. If it takes too long, refresh later.',
      empty: 'No suggestions in this round.',
      myVote: 'Voted',
      mySuggestion: 'My suggestion',
      withdrawn: 'Withdrawn',
      invalidated: 'Invalidated',
      voteCount: 'Votes: {count}',
      withdrawVote: 'Withdraw vote',
      vote: 'Vote',
      withdrawSuggestion: 'Withdraw suggestion',
      finalizeSuggestion: 'Finalize suggestion',
      revokeReason: 'Reviewer revoked the finalization in the translation workbench'
    },
    toast: {
      loadListFailed: 'Could not load units',
      refreshListFailed: 'Could not refresh list',
      loadMoreFailed: 'Could not load more units',
      lastItem: 'This is the last unit',
      firstItem: 'This is the first unit',
      loadNextFailed: 'Could not load the next unit',
      loadPrevFailed: 'Could not load the previous unit',
      submitFailed: 'Could not submit a suggestion for {key}',
      submittedRefreshFailed: 'Suggestion submitted, but the unit could not be refreshed',
      submitted: 'Suggestion submitted',
      submittedDescription: 'Suggestion for {key} submitted.',
      filterChanged: 'The filter changed, so the workbench did not move to the next unit.',
      movedTo: 'Moved to {key}',
      nextFallback: 'next unit',
      voteWithdrawn: 'Vote withdrawn',
      voted: 'Vote recorded',
      voteFailed: 'Vote failed',
      withdrawn: 'Suggestion withdrawn',
      withdrawFailed: 'Could not withdraw suggestion',
      finalized: 'Finalized',
      finalizedDescription: 'The export job is queued. The sync worker will push it to the configured branch in the background.',
      finalizeFailed: 'Finalization failed',
      finalRevoked: 'Finalization revoked',
      revokeFinalFailed: 'Could not revoke finalization',
      conflictAccepted: 'Repository version accepted',
      conflictReapplied: 'Platform version reapplied',
      conflictFailed: 'Could not resolve conflict',
      refreshAfterActionFailed: 'Action completed, but the unit could not be refreshed'
    },
    notice: {
      submitted: 'Suggestion submitted.',
      lastItem: 'Suggestion submitted. This is the last unit.',
      refreshFailed: 'Suggestion submitted, but the unit could not be refreshed, so the workbench did not advance.'
    },
    confirm: {
      relatedContent: 'Related content',
      compareContent: 'Comparison',
      withdraw: {
        title: 'Withdraw this suggestion?',
        description: 'The suggestion will no longer count in votes and cannot be restored.',
        confirm: 'Withdraw suggestion'
      },
      finalize: {
        title: 'Finalize this suggestion?',
        description: 'This suggestion will become the current finalization and will be queued for push to the configured repository branch. The existing finalization will be replaced.',
        confirm: 'Finalize suggestion'
      },
      revokeFinal: {
        title: 'Revoke the current finalization?',
        description: 'Content already pushed to the repository will not be rolled back automatically.',
        confirm: 'Revoke finalization'
      },
      resolveAccept: {
        title: 'Accept the repository version?',
        description: 'The platform finalization will be discarded and the current repository content will be kept.',
        confirm: 'Accept repository version'
      },
      resolveReapply: {
        title: 'Reapply the platform version?',
        description: 'The platform finalization will overwrite the current repository content and record a sync commit.',
        confirm: 'Reapply platform version'
      },
      missingNode: '(node does not exist in the repository)',
      noFinalText: '(no platform finalization text)'
    }
  },
  admin: {
    title: 'Platform admin',
    refresh: 'Refresh data',
    tabs: {
      users: 'Users',
      rules: 'Permission rules',
      grants: 'Manual grants',
      hostKeys: 'SSH host keys'
    },
    forbiddenTitle: 'Platform admins only',
    forbiddenDescription: 'Platform admin is used to inspect GitHub attributes, maintain platform rules and manual grants, and pin SSH host keys.',
    users: {
      search: 'Search users',
      searchPlaceholder: 'GitHub login or display name',
      searchButton: 'Search',
      clear: 'Clear',
      empty: 'No signed-in users found.',
      facts: 'Attributes: {status}',
      factsStatus: {
        missing: 'Not synced',
        ok: 'OK',
        partial: 'Partial',
        error: 'Failed'
      },
      uuid: 'Platform user UUID: {id}',
      copyUuid: 'Copy user UUID',
      githubRegistered: 'GitHub account created: {date}',
      emailDomain: 'Primary email domain: {domain} (verified)',
      emailUnverified: 'Primary email domain: not verified',
      factsSynced: 'Attributes synced: {date}',
      org: 'Organization {login} ({id})',
      team: 'Team {slug} ({id})',
      noOrgs: 'No visible organizations or teams'
    },
    rules: {
      scopePlatform: 'Platform rule',
      scopeProject: 'Project rule',
      enabled: 'Enabled',
      disabled: 'Disabled',
      version: 'v{version}',
      project: 'Project: {id}',
      enable: 'Enable',
      disable: 'Disable',
      newTitle: 'New rule',
      newDescription: 'Rules match GitHub account age, verified email domain, and organization or team numeric IDs. Multiple conditions are combined with AND. Rules cannot grant platform admin.',
      scope: 'Rule scope',
      projectUuid: 'Project UUID',
      projectUuidPlaceholder: 'Project UUID',
      role: 'Grant role',
      create: 'Create rule',
      scopeOptions: {
        platform: 'Platform rule (applies to all accessible projects)',
        project: 'Project rule (applies to one project)'
      },
      roleOptions: {
        platformReviewer: 'Platform reviewer (global review permissions)',
        member: 'Project member (can access restricted projects)',
        reviewer: 'Project reviewer (can review and finalize)',
        manager: 'Project manager (can manage components and sync)'
      }
    },
    grants: {
      empty: 'No active manual grants.',
      platformScope: 'Platform scope',
      projectScope: 'Project scope',
      userUuid: 'User UUID: {id}',
      project: 'Project: {name}',
      projectWithId: '({id})',
      grantedAt: 'Granted {date}',
      revoke: 'Revoke',
      newTitle: 'New manual grant',
      newDescription: 'Manual grants are not affected by GitHub attribute changes and can only be revoked by an administrator. Platform admins can only be created through manual grants.',
      userUuidLabel: 'User UUID',
      userUuidHint: 'Copy from the user list above',
      userUuidPlaceholder: 'User UUID',
      scope: 'Grant scope',
      role: 'Grant role',
      create: 'Create manual grant',
      scopeOptions: {
        platform: 'Platform scope',
        project: 'Project scope'
      },
      roleOptions: {
        platformAdmin: 'Platform admin (manual grant; use with care)',
        platformReviewer: 'Platform reviewer (all accessible projects)',
        member: 'Project member',
        reviewer: 'Project reviewer',
        manager: 'Project manager'
      }
    },
    hostKeys: {
      title: 'SSH host key pinning',
      description: 'The sync worker trusts only the built-in GitHub host keys and self-hosted host keys confirmed here. Before adding a key, verify the SHA256 fingerprint through a trusted channel published by the provider, then paste the corresponding known_hosts public key line.',
      empty: 'No additional self-hosted SSH host keys pinned.',
      confirmed: 'Confirmed',
      fingerprint: 'Fingerprint: {fingerprint} · Confirmed on {date}',
      addTitle: 'Add a verified SSH host key',
      host: 'Hostname',
      hostPlaceholder: 'git.example.com',
      port: 'Port',
      keyType: 'Key type',
      fingerprintLabel: 'SHA256 fingerprint',
      fingerprintHint: 'Format: SHA256:<base64>, from provider documentation or manual verification',
      fingerprintPlaceholder: 'SHA256:...',
      publicKey: 'known_hosts public key blob (base64)',
      publicKeyPlaceholder: 'AAAAC3NzaC1lZDI1NTE5AAAA...',
      confirm: 'Confirm and pin'
    },
    toast: {
      refreshFailed: 'Could not refresh admin data',
      searchFailed: 'Could not search users',
      ruleConditionRequired: 'Add at least one rule condition',
      projectUuidRequired: 'Enter a project UUID',
      ruleCreated: 'Rule created',
      ruleCreateFailed: 'Could not create rule',
      ruleDisabled: 'Rule disabled',
      ruleEnabled: 'Rule enabled',
      ruleUpdateFailed: 'Could not update rule',
      userUuidRequired: 'Enter a user UUID',
      grantCreated: 'Manual grant created',
      grantCreateFailed: 'Could not create grant',
      grantRevoked: 'Grant revoked',
      grantRevokeFailed: 'Could not revoke grant',
      hostKeyRequired: 'Enter the hostname, public key, and fingerprint',
      hostKeyAdded: 'SSH host key pinned',
      hostKeyFailed: 'Could not add host key',
      uuidCopied: 'User UUID copied'
    },
    revokeConfirm: 'Revoke the {role} grant for @{login}?'
  },
  errors: {
    requestFailed: 'Request failed. Try again later.',
    network: 'Network request failed. Check your connection and try again.',
    status: {
      400: 'Invalid request parameters.',
      401: 'Your session has expired. Sign in again.',
      403: 'You do not have permission to perform this action.',
      404: 'The resource does not exist or you do not have access.',
      409: 'The resource state changed. Refresh and try again.',
      422: 'The submitted content is invalid. Check it and try again.',
      429: 'Too many requests. Try again later.',
      500: 'The service is temporarily unavailable. Try again later.',
      502: 'The service is temporarily unavailable. Try again later.',
      503: 'The service is temporarily unavailable. Try again later.'
    },
    codes: {
      bad_request: 'Invalid request parameters.',
      unauthenticated: 'Your session has expired. Sign in again.',
      forbidden: 'You do not have permission to perform this action.',
      not_found: 'The resource does not exist or you do not have access.',
      rate_limited: 'Too many requests. Try again later.',
      internal_error: 'The service is temporarily unavailable. Try again later.',
      route_not_found: 'The API endpoint does not exist.',
      conflict: 'The resource already exists or conflicts with another resource.',
      idempotency_conflict: 'This request was already processed. Do not submit it again.',
      component_changed: 'The component remote URL changed. Refresh and try again.',
      conflict_changed: 'The conflict state changed. Refresh and try again.',
      conflict_resolved: 'This conflict has already been resolved.',
      credential_scheme_mismatch: 'The credential type does not match the remote URL scheme.',
      duplicate_locale: 'The language is duplicated.',
      duplicate_repo_path: 'The repository path is duplicated.',
      finalization_not_active: 'Only the active finalization can be revoked.',
      invalid_branch: 'The branch name is invalid.',
      invalid_credential_payload: 'SSH key credentials are generated by the server and take no token or username.',
      invalid_credential_type: 'The credential type is invalid.',
      invalid_datetime: 'The time format is invalid.',
      invalid_description: 'The description cannot exceed 4000 characters.',
      invalid_expiry: 'The expiration time must be later than the publish time.',
      invalid_files: 'A resource group must contain 1 to 64 language file mappings.',
      invalid_finalize_mode: 'The finalization mode is invalid.',
      invalid_fingerprint: 'The fingerprint must use the SHA256:<base64> format.',
      invalid_grant: 'The grant scope and role combination is invalid.',
      invalid_host: 'The hostname must be a lowercase DNS name and cannot be localhost.',
      invalid_key_type: 'This SSH host key type is not supported.',
      invalid_limits: 'Voting or sync settings are out of range.',
      invalid_locale: 'The language tag is invalid.',
      invalid_name: 'The name must be 1 to 120 characters long.',
      invalid_port: 'The port must be between 1 and 65535.',
      invalid_public_key: 'The public key must be the base64 public key blob from a known_hosts entry.',
      invalid_reason: 'The reason cannot exceed 1000 characters.',
      invalid_reference_locale: 'The reference language must differ from the source language.',
      invalid_remote_url: 'The remote URL must be a safe public https or ssh Git URL.',
      invalid_repo_path: 'The repository path must be a safe relative path.',
      invalid_resolution: 'The conflict resolution is invalid.',
      invalid_rule: 'The rule configuration is invalid.',
      invalid_rule_scope: 'The rule scope does not match the project ID.',
      invalid_rule_target: 'This scope cannot grant the selected role.',
      invalid_target_locale: 'The target language is not enabled for this project.',
      invalid_target_locales: 'The target language configuration is invalid.',
      invalid_text: 'The text content is invalid.',
      invalid_token: 'The token must be 1 to 8192 non-whitespace characters.',
      invalid_translations: 'A term cannot have more than 64 translations.',
      invalid_username: 'The username is invalid.',
      invalid_visibility: 'The visibility setting is invalid.',
      locale_not_mapped: 'The resource group has no target file mapping for this language.',
      missing_source_file: 'The resource group must map the source language file.',
      path_already_mapped: 'This repository path is already mapped.',
      project_not_found: 'The project does not exist or is not active.',
      round_closed: 'This round is closed.',
      round_finalized: 'This round has already been finalized.',
      round_not_open: 'This round cannot be finalized right now.',
      rule_version_conflict: 'The rule changed. Refresh and try again.',
      self_vote_not_allowed: 'You cannot vote for your own suggestion.',
      source_changed: 'The source text changed. Refresh and try again.',
      source_not_mapped: 'The resource group has no source file mapping.',
      stale_source: 'The source text changed, so this suggestion cannot be finalized.',
      suggestion_finalized: 'This suggestion has already been finalized.',
      suggestion_invalidated: 'This suggestion has been invalidated.',
      suggestion_unavailable: 'This suggestion was withdrawn, invalidated, or does not belong to this round.',
      sync_paused: 'Sync is paused for this component.',
      unit_orphaned: 'This unit is orphaned.',
      unknown_locale: 'This language is not configured for the project.',
      user_not_found: 'The target user has not signed in to the platform yet.'
    }
  }
}
