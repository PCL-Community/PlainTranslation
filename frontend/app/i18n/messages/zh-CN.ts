export const zhCN = {
  app: {
    title: 'PlainTranslation',
    subtitle: 'XAML 翻译协作平台'
  },
  common: {
    cancel: '取消',
    retry: '重试',
    refresh: '刷新',
    backToProject: '返回项目',
    backToProjects: '返回项目列表',
    switchLanguage: '切换界面语言',
    itemCount: '{count} 条',
    copyFailed: '复制失败，请手动选择文本复制。'
  },
  nav: {
    projects: '项目',
    announcements: '公告',
    admin: '平台管理',
    logout: '退出登录',
    notLoggedIn: '未登录'
  },
  status: {
    all: '全部状态',
    untranslated: '未翻译',
    open: '征集中',
    repoPublished: '仓库已有译文',
    pendingPush: '待推送',
    inSync: '已同步',
    staleSource: '原文已变更',
    conflict: '同步冲突',
    orphan: '已废弃'
  },
  roles: {
    platformAdmin: '平台管理员',
    platformReviewer: '平台评审者',
    member: '项目成员',
    reviewer: '项目评审者',
    manager: '项目管理者'
  },
  finalizeModes: {
    manual: '人工评审定稿',
    vote: '按票数自动定稿'
  },
  visibility: {
    authenticated: '登录用户可见',
    restricted: '受限项目'
  },
  scopes: {
    global: '全站公告',
    project: '项目公告',
    component: '部件公告'
  },
  syncStatus: {
    queued: '排队中',
    running: '同步中',
    succeeded: '成功',
    failed: '失败',
    conflict: '存在冲突',
    none: '未同步'
  },
  conditions: {
    types: {
      accountAgeDays: '账号注册天数',
      emailDomain: '邮箱域名',
      githubOrg: 'GitHub 组织',
      githubTeam: 'GitHub 团队'
    },
    unknown: '未知条件',
    summaries: {
      accountAgeDays: 'GitHub 账号注册满 {days} 天',
      emailDomainExact: '已验证主邮箱域名等于 {domain}',
      emailDomainSubdomains: '已验证主邮箱域名属于 {domain} 或其子域',
      githubOrg: '属于 GitHub 组织（数字 ID：{id}）',
      githubTeam: '属于 GitHub 团队（数字 ID：{id}）'
    },
    builder: {
      empty: '尚未添加条件。至少添加一个条件，多个条件之间为“并且”关系。',
      remove: '删除条件',
      daysUnit: '天',
      exampleDays: '例如 180',
      matchMode: '匹配方式',
      exact: '等于该域名',
      subdomains: '等于该域名或其子域',
      orgIdPlaceholder: 'GitHub 组织数字 ID',
      teamIdPlaceholder: 'GitHub 团队数字 ID',
      add: '添加条件'
    }
  },
  login: {
    subtitle: '面向 WPF / Avalonia ResourceDictionary 的翻译协作平台',
    errorTitle: '登录未完成',
    notConfiguredTitle: 'GitHub 登录尚未配置',
    notConfiguredDescription: '请联系平台管理员配置 GitHub OAuth App。',
    githubButton: '使用 GitHub 登录',
    hint: '仅支持 GitHub 登录。登录后可浏览项目、提交译文建议并参与投票；评审与管理权限由项目规则或管理员授予。',
    footer: '定稿译文由同步器直接提交到部件配置的 Git 分支。',
    errors: {
      github_not_configured: 'GitHub OAuth 尚未配置。',
      oauth_denied: 'GitHub 授权已取消。',
      oauth_failed: 'GitHub OAuth 请求无效，请重试。',
      oauth_exchange_failed: 'GitHub 授权码交换失败，请重新登录。',
      identity_failed: '无法读取 GitHub 身份信息，请重试。',
      state_failed: '登录状态校验失败或已过期，请重新发起登录。',
      default: '登录过程出现问题，请重试。'
    }
  },
  projects: {
    title: '项目',
    new: '新建项目',
    loadErrorTitle: '无法加载项目',
    emptyTitle: '暂无可访问的项目',
    emptyDescription: '平台管理员可创建项目并添加部件；普通用户可在项目中提交建议和参与投票。',
    createFirst: '创建第一个项目',
    openAria: '打开项目',
    noDescription: '暂无项目描述',
    sourceLocale: '源语言',
    referenceLocale: '参考',
    targetLocales: '目标语言',
    canManage: '可管理',
    canReview: '可评审',
    enter: '进入项目',
    modal: {
      title: '新建项目',
      description: '项目统一配置术语表、语言和定稿策略；每个部件绑定一个 Git 仓库。',
      name: '项目名称',
      namePlaceholder: '例如 PlainTool',
      descriptionLabel: '描述',
      descriptionPlaceholder: '项目用途、仓库范围等',
      visibility: '可见性',
      finalizeMode: '定稿方式',
      sourceLocale: '源语言',
      sourceLocaleHint: 'BCP 47，例如 en-US',
      referenceLocale: '参考语言',
      referenceLocaleHint: '可选，必须不同于源语言',
      targetLocales: '目标语言',
      targetLocalesHint: '用逗号分隔，例如 zh-CN, ja-JP',
      minVotes: '最低票数',
      minParticipants: '最低参与人数',
      voteDuration: '投票时长（小时）',
      syncInterval: '定时同步间隔（分钟）',
      create: '创建项目'
    },
    options: {
      visibility: {
        authenticated: '所有登录用户可见',
        restricted: '受限项目（规则或授权）'
      },
      finalize: {
        manual: '人工评审定稿',
        vote: '按票数自动定稿'
      }
    },
    validation: {
      name: '请输入项目名称。',
      targetLocales: '请至少填写一个目标语言。'
    },
    toast: {
      created: '项目已创建'
    }
  },
  project: {
    titleFallback: '项目',
    settings: '项目设置',
    loadErrorTitle: '无法加载项目',
    noDescription: '暂无项目描述',
    sourceLocale: '源语言',
    referenceLocale: '参考语言',
    targetLocales: '目标语言',
    voteThreshold: '投票定稿门槛：最高票不少于 {minVotes} 票，参与人数不少于 {minParticipants} 人，投票时长 {hours} 小时；平票或未达门槛时转人工评审。',
    glossary: '术语表',
    announcements: '公告',
    components: {
      title: '部件',
      description: '每个部件绑定一个 Git 仓库和分支，并在部件内配置 ResourceDictionary 文件映射。',
      add: '添加部件',
      emptyTitle: '暂无部件',
      emptyDescription: '添加部件并绑定 Git 仓库后，配置资源组和文件映射即可首次同步源文。',
      addFirst: '添加第一个部件',
      syncEnabled: '同步已启用',
      syncPaused: '同步已暂停',
      credentialSsh: 'SSH 密钥',
      credentialHttps: 'HTTPS 凭据',
      credentialMissing: '未配置凭据',
      branch: '分支：{branch}',
      detail: '部件详情',
      translate: '进入翻译'
    },
    announcementsSection: {
      title: '项目与部件公告',
      description: '公告正文按纯文本显示，仅对有权访问该项目的用户可见。',
      publish: '发布公告',
      empty: '暂无项目或部件公告。'
    },
    announcement: {
      pinned: '置顶',
      edit: '编辑公告',
      archive: '归档公告',
      publishedAt: '发布于 {date}',
      expiresAt: '过期于 {date}',
      archiveConfirm: '确认归档公告“{title}”？',
      archived: '公告已归档',
      archiveFailed: '归档失败'
    },
    componentModal: {
      title: '添加部件',
      description: '每个部件对应一个远程 Git 仓库和一个目标分支。',
      name: '部件名称',
      namePlaceholder: '例如 App 主程序',
      remoteUrl: '远程 Git 地址',
      remoteUrlHint: '支持 https://、ssh:// 或 git@host:path',
      remoteUrlPlaceholder: 'https://github.com/owner/repo.git',
      branch: '分支',
      branchPlaceholder: 'main',
      syncEnabled: '启用同步',
      create: '创建部件',
      validation: '请填写部件名称、远程 Git 地址和分支。',
      created: '部件已创建'
    }
  },
  glossary: {
    title: '项目术语表',
    add: '新增术语',
    loadErrorTitle: '无法加载术语表',
    intro: '统一术语表由项目内所有部件共用。翻译工作台会自动匹配原文中的术语并显示目标语言译法；术语仅作提示，不会自动改写译文。',
    columns: {
      sourceTerm: '源术语',
      translations: '各语言建议译法',
      note: '说明'
    },
    noTranslations: '暂无译法',
    caseSensitive: '区分大小写',
    doNotTranslate: '禁止翻译',
    edit: '编辑术语',
    delete: '删除术语',
    empty: '暂无术语。评审者可新增术语，并为各语言维护建议译法。',
    modal: {
      editTitle: '编辑术语',
      createTitle: '新增术语',
      description: '统一术语表由项目内所有部件共用。',
      sourceTerm: '源术语',
      sourceTermPlaceholder: '例如 Workspace',
      caseSensitive: '区分大小写',
      doNotTranslate: '不翻译（保留原文）',
      note: '术语说明',
      notePlaceholder: '可选的使用场景或上下文说明',
      translations: '各语言建议译法',
      translationPlaceholder: '{locale} 建议译法（可选）',
      save: '保存修改',
      create: '创建术语'
    },
    validation: {
      sourceTerm: '源术语不能为空。'
    },
    toast: {
      updated: '术语已更新',
      created: '术语已创建',
      deleted: '术语已删除',
      deleteFailed: '删除失败'
    },
    deleteConfirm: '确认删除术语“{term}”？'
  },
  settings: {
    title: '项目设置',
    loadErrorTitle: '无法加载项目设置',
    readOnlyTitle: '仅项目管理者可修改设置',
    readOnlyDescription: '你可以查看此页面，但保存设置、规则和授权时会被服务器拒绝。',
    basic: {
      title: '基本设置与定稿策略',
      description: '配置项目语言、可见性、投票门槛和同步间隔。源语言创建后不可更改。'
    },
    fields: {
      name: '项目名称',
      visibility: '可见性',
      description: '描述',
      sourceLocale: '源语言',
      sourceLocaleHint: '不可修改',
      referenceLocale: '参考语言',
      referenceLocaleHint: '必须不同于源语言；留空则不修改',
      targetLocales: '目标语言',
      targetLocalesHint: '逗号分隔',
      finalizeMode: '定稿方式',
      minVotes: '最低票数',
      minParticipants: '最低参与人数',
      voteDuration: '投票时长（小时）',
      syncInterval: '定时同步间隔（分钟）'
    },
    save: '保存项目设置',
    rules: {
      title: '项目权限规则',
      description: '根据 GitHub 属性自动授予项目成员、评审者或管理者角色。多个条件之间为“并且”关系；手动授权不受规则撤销影响。',
      empty: '暂无项目规则。',
      enabled: '已启用',
      disabled: '已停用',
      enable: '启用',
      disable: '停用',
      newTitle: '新增项目规则',
      role: '授予角色',
      create: '创建规则',
      roleOptions: {
        member: '项目成员（可访问受限项目）',
        reviewer: '项目评审者（可定稿、管理术语）',
        manager: '项目管理者（可管理部件、同步、规则）'
      }
    },
    grants: {
      title: '项目人工授权',
      description: '手动授予项目成员、评审者或管理者身份。项目规则不能授予平台管理员，也不能绕过平台级规则。',
      empty: '暂无人工授权。',
      userId: '用户 ID：{id}',
      grantedAt: '授予于 {date}',
      revoke: '撤销',
      userIdLabel: '用户 ID（UUID）',
      userIdHint: '用户首次 GitHub 登录后生成，可在平台管理页查看',
      role: '项目角色',
      grant: '授权'
    },
    validation: {
      nameAndTargets: '项目名称和目标语言不能为空。'
    },
    toast: {
      saved: '项目设置已保存',
      ruleConditionRequired: '请至少添加一个规则条件',
      ruleCreated: '项目规则已创建',
      ruleCreateFailed: '创建规则失败',
      ruleDisabled: '规则已停用',
      ruleEnabled: '规则已启用',
      ruleUpdateFailed: '更新规则失败',
      userIdRequired: '请输入用户 UUID',
      grantCreated: '人工授权已创建',
      grantFailed: '授权失败',
      grantRevoked: '授权已撤销',
      grantRevokeFailed: '撤销失败'
    },
    revokeConfirm: '确认撤销 @{login} 的“{role}”授权？'
  },
  announcements: {
    title: '公告',
    publishGlobal: '发布全站公告',
    loadErrorTitle: '无法加载公告',
    empty: '暂无有效公告。',
    edit: '编辑公告',
    archive: '归档公告',
    publishedAt: '发布于 {date}',
    expiresAt: '过期于 {date}',
    pinned: '置顶',
    archiveConfirm: '确认归档公告“{title}”？',
    archived: '公告已归档',
    archiveFailed: '归档失败'
  },
  projectAnnouncements: {
    title: '项目公告',
    publish: '发布公告',
    loadErrorTitle: '无法加载公告',
    empty: '暂无项目或部件公告。'
  },
  announcementModal: {
    editTitle: '编辑公告',
    createTitle: '发布公告',
    editDescription: '修改标题、正文与置顶状态。',
    createDescription: '发布{scope}。正文按纯文本显示。',
    title: '标题',
    titlePlaceholder: '公告标题',
    body: '正文（纯文本，保留换行）',
    bodyPlaceholder: '公告内容',
    publishAt: '发布时间（可选，留空则立即发布）',
    expiresAt: '过期时间（可选）',
    pinned: '置顶公告',
    save: '保存修改',
    publish: '发布公告',
    validation: '标题和正文不能为空。',
    missingProject: '缺少项目 ID。',
    missingComponent: '缺少部件 ID。',
    toast: {
      updated: '公告已更新',
      created: '公告已发布'
    }
  },
  component: {
    titleFallback: '部件详情',
    translate: '进入翻译',
    loadErrorTitle: '无法加载部件',
    notFound: '部件不存在或无权访问。',
    syncEnabled: '同步已启用',
    syncPaused: '同步已暂停',
    credentialSsh: 'SSH 密钥',
    credentialHttps: 'HTTPS 凭据',
    credentialMissing: '未配置凭据',
    resyncQueued: '已排队重新同步',
    branch: '分支：{branch}',
    updatedAt: '最近更新：{date}',
    syncNow: '立即同步',
    pauseSync: '暂停同步',
    resumeSync: '恢复同步',
    credentials: {
      title: '仓库凭据',
      description: '凭据在服务端加密保存，保存后不再返回明文。导入公开仓库时可暂不配置凭据；写回译文需要具备写权限的凭据。',
      username: '用户名：{username}',
      updatedAt: '更新于 {date}',
      lastUsedAt: '最近使用 {date}',
      fingerprint: '指纹：{fingerprint}',
      copySsh: '复制 SSH 公钥',
      sshHint: '请将该公钥添加为仓库的 Deploy Key 并授予写权限，同时在平台管理中固定该 SSH 主机的 known_hosts 主机密钥。',
      usernameLabel: '用户名',
      usernamePlaceholder: 'x-access-token',
      tokenLabel: '令牌 / 密码',
      tokenHint: '不会显示明文',
      tokenPlaceholder: 'GitHub Fine-grained PAT 或 Git 密码',
      saveHttps: '保存 HTTPS 凭据',
      regenerateSsh: '重新生成 Ed25519 SSH 密钥',
      regenerateHint: '重新生成后，需将新公钥添加到仓库并移除旧公钥。'
    },
    groups: {
      title: '资源组与文件映射',
      description: '每个资源组显式映射源语言、参考语言和各目标语言对应的仓库相对路径，不依赖命名猜测。',
      add: '添加资源组',
      empty: '暂无资源组。每个资源组至少需映射源语言文件路径；缺失的目标语言文件会在首次导出时由源文件生成。',
      edit: '编辑资源组'
    },
    syncRuns: {
      title: '同步记录',
      empty: '暂无同步记录。点击“立即同步”或等待定时同步。',
      phase: '阶段：{phase}',
      filesScanned: '扫描文件 {count}',
      unitsUpdated: '更新条目 {count}',
      finalsPushed: '推送定稿 {count}',
      commit: '提交：{sha}',
      errorCode: '错误码：{code}'
    },
    conflicts: {
      title: '同步冲突',
      description: '平台定稿后，若仓库中同一节点被外部修改，系统不会自动覆盖，需由评审者选择接受仓库版本或重新应用平台版本。',
      empty: '暂无未解决的冲突。',
      detectedAt: '检测于 {date}',
      platformText: '平台待推送译文',
      repoText: '仓库当前内容',
      missingNode: '（文件或节点已不存在）',
      acceptRepo: '接受仓库版本',
      reapplyFinal: '重新应用平台版本',
      remoteCommit: '远端提交 {sha}'
    },
    announcements: {
      title: '部件公告',
      description: '仅针对当前部件的公告，会显示在翻译工作台和项目公告页。',
      publish: '发布部件公告',
      empty: '暂无部件公告。'
    },
    groupModal: {
      editTitle: '编辑资源组',
      createTitle: '新增资源组',
      description: '显式映射每种语言到仓库内的一个 ResourceDictionary 文件路径。',
      name: '资源组名称',
      namePlaceholder: '例如 Strings',
      files: '语言与仓库文件路径',
      addLanguage: '添加语言',
      language: '语言',
      repoPath: '仓库相对路径',
      repoPathHint: '不要以 / 开头，也不要包含 ..',
      repoPathPlaceholder: 'Resources/Strings.zh-CN.xaml',
      removeLanguage: '删除语言映射',
      save: '保存资源组',
      create: '创建资源组'
    },
    validation: {
      groupName: '请输入资源组名称。',
      groupFiles: '至少配置一条语言文件映射，且必须包含源语言。',
      credentials: '请填写用户名和令牌。'
    },
    toast: {
      syncCoalesced: '同步任务已合并排队',
      syncQueued: '同步任务已排队',
      syncQueuedDescription: '同步器将在后台拉取并处理待推送定稿，稍后刷新查看结果。',
      syncFailed: '触发同步失败',
      syncPaused: '同步已暂停',
      syncResumed: '同步已恢复',
      syncToggleFailed: '更新同步开关失败',
      credentialSaved: 'HTTPS 凭据已加密保存',
      sshGenerated: 'SSH 密钥已生成',
      sshGeneratedDescription: '请复制公钥，并将其添加为具有写权限的 Deploy Key。',
      groupUpdated: '资源组已更新',
      groupCreated: '资源组已创建',
      conflictAccepted: '已接受仓库版本',
      conflictReapplied: '已重新应用平台版本，导出已排队',
      conflictFailed: '解决冲突失败',
      sshCopied: 'SSH 公钥已复制'
    },
    conflictConfirm: '确认对 {key}（{locale}）执行“{action}”？',
    conflictActions: {
      acceptRepo: '接受仓库版本（撤销平台待推送定稿）',
      reapplyFinal: '重新应用平台版本（基于当前仓库内容重新提交定稿）'
    },
    triggers: {
      manual: '手动',
      export: '定稿导出',
      periodic: '定时'
    },
    localeOptions: {
      source: '源语言',
      reference: '参考语言',
      target: '目标语言'
    }
  },
  translate: {
    page: {
      title: '翻译工作台',
      backComponentTitle: '返回部件详情',
      component: '部件详情',
      backProjectTitle: '返回项目',
      project: '项目'
    },
    toolbar: {
      targetLocale: '目标语言',
      searchPlaceholder: '搜索 key 或原文',
      searchAria: '搜索条目',
      clearSearch: '清除搜索',
      clearFilters: '清除筛选',
      prev: '上一条',
      next: '下一条'
    },
    errors: {
      initTitle: '无法打开翻译工作台',
      detailTitle: '无法加载条目',
      backToList: '返回列表',
      componentNotFound: '部件不存在或无权访问。',
      noTargetLocales: '项目尚未配置目标语言。',
      unitNotInComponent: '条目不属于当前部件。'
    },
    empty: {
      title: '从列表选择一个条目开始翻译',
      description: '工作台展示原文、参考语言、译文建议与投票情况。按 Ctrl/⌘ + Enter 可提交并继续。'
    },
    header: {
      preserveSpace: '保留空白',
      sourceLocale: '源语言：{locale}',
      referenceLocale: '参考语言：{locale}',
      resourceGroup: '资源组：{id}',
      lastPushed: '最近推送：{date}',
      commit: '提交：{sha}',
      backToList: '返回条目列表'
    },
    list: {
      title: '条目',
      loaded: '已加载 {count} 条',
      refresh: '刷新列表',
      refreshTitle: '刷新当前筛选结果',
      empty: '当前筛选条件下没有条目。',
      loadMore: '加载更多',
      allLoaded: '已加载全部匹配条目',
      offFilter: '已不在当前筛选结果中',
      current: '当前条目'
    },
    filter: {
      title: '按状态筛选',
      retry: '重试',
      countsHint: '打开筛选菜单时加载数量。',
      button: '筛选',
      buttonWithStatus: '筛选：{status}'
    },
    source: {
      title: '原文'
    },
    reference: {
      title: '参考语言',
      empty: '该项目或资源组暂无参考语言译文。',
      sources: {
        platformFinal: '平台定稿',
        referenceFile: '仓库参考文件',
        repository: '仓库译文'
      }
    },
    glossary: {
      title: '命中术语',
      doNotTranslate: '不翻译',
      caseSensitive: '区分大小写',
      insertTitle: '在光标处插入“{text}”',
      noTranslation: '{locale} 暂无术语译法',
      otherTranslation: '{locale}：{translation}'
    },
    history: {
      title: '定稿历史',
      current: '当前版本',
      revoked: '已撤回',
      superseded: '已被替代',
      stale: '原文已变更',
      methodVote: '投票定稿',
      methodManual: '人工定稿',
      revokeReason: '撤回原因：{reason}'
    },
    conflict: {
      title: '同步冲突',
      waiting: '等待同步器确认',
      platformFinal: '平台定稿',
      repoCurrent: '仓库当前内容',
      missingNode: '（文件或节点已不存在）',
      acceptRepo: '接受仓库版本',
      reapplyFinal: '重新应用平台版本',
      reviewerOnly: '该冲突需由评审者处理。若同步器尚未写入冲突记录，请刷新页面或等待下一次同步完成。'
    },
    announcements: {
      title: '项目与部件公告',
      pinned: '置顶',
      dismiss: '收起公告：{title}'
    },
    target: {
      title: '目标语言与建议',
      immutableHint: '建议提交后不可修改',
      newSuggestion: '提交新的译文建议',
      firstSuggestion: '提交第一条建议',
      preserveSpaceHint: '未启用 xml:space="preserve"，仅支持单行文本和单个内部空格。',
      placeholder: '输入纯文本译文，不要包含 XAML 标签或标记扩展',
      helpRound: '建议提交后进入当前轮次，不可修改；撤回后可重新提交。',
      helpRoundVote: '提交后将开启 {hours} 小时投票轮次（最高票不少于 {minVotes} 票，参与人数不少于 {minParticipants} 人）。',
      helpRoundManual: '提交后将开启人工评审轮次，评审者将从建议中选定最终译文。',
      charCount: '{count} / 20000 字符',
      shortcutContinue: 'Ctrl/⌘ + Enter：提交并继续',
      shortcutStay: 'Ctrl/⌘ + Shift + Enter：提交',
      submit: '提交',
      submitContinue: '提交并继续',
      submitTitle: '提交建议并留在当前条目（Ctrl/⌘ + Shift + Enter）',
      submitContinueTitle: '提交建议并进入当前筛选下的下一条（Ctrl/⌘ + Enter）',
      cannotSubmitTitle: '当前不能提交建议',
      cannotSubmitDescription: '当前无法提交建议：缺少建议权限、轮次已截止，或项目未启用该目标语言。',
      sourceMissingTitle: '源文已不存在',
      sourceMissingDescription: '该条目在源文件中已被删除或重命名，仅可查看历史，无法继续建议或定稿。',
      repoCurrent: '仓库当前译文',
      repoFallback: '仓库文件目前仅含源文回退内容，尚无正式译文。',
      repoEmpty: '仓库中尚无该条目的正式译文。',
      platformFinal: '平台定稿',
      finalMethodVote: '投票定稿',
      finalMethodManual: '人工定稿',
      finalStale: '原文已变更',
      finalPushed: '已推送',
      finalPendingPush: '待推送',
      finalizedAt: '定稿于 {date}',
      pushedAt: '推送于 {date}',
      revokeFinal: '撤回定稿',
      noFinal: '尚无平台定稿。'
    },
    validation: {
      tooLong: '译文不能超过 20000 个字符。',
      invalidChars: '译文包含无法写入 XAML 的字符。',
      whitespace: '该条目未启用空白保留：仅支持单行文本，空格仅可出现在文字之间，且不能连续。'
    },
    round: {
      title: '本轮建议',
      modeVote: '投票定稿',
      modeManual: '人工定稿',
      stateOpen: '进行中',
      stateManualReview: '人工复核',
      closesAt: '截止：{date}',
      minVotes: '最高票不少于 {count} 票',
      minParticipants: '参与人数不少于 {count} 人（当前 {current} 人）',
      manualReviewTitle: '轮次已截止，等待评审处理',
      manualReviewDescription: '平票或未达到票数门槛，评审者可直接采纳一条建议定稿。',
      votingClosedTitle: '投票时间已到',
      votingClosedDescription: '等待同步器结算本轮次；若长时间未处理，请稍后刷新。',
      empty: '本轮暂无建议。',
      myVote: '已投票',
      mySuggestion: '我的建议',
      withdrawn: '已撤回',
      invalidated: '已作废',
      voteCount: '{count} 票',
      withdrawVote: '撤回投票',
      vote: '投票',
      withdrawSuggestion: '撤回建议',
      finalizeSuggestion: '采纳并定稿',
      revokeReason: '评审者在工作台撤回定稿'
    },
    toast: {
      loadListFailed: '加载条目失败',
      refreshListFailed: '刷新列表失败',
      loadMoreFailed: '加载更多条目失败',
      lastItem: '已是最后一条',
      firstItem: '已是最前一条',
      loadNextFailed: '加载下一条失败',
      loadPrevFailed: '加载上一条失败',
      submitFailed: '提交 {key} 的建议失败',
      submittedRefreshFailed: '建议已提交，但刷新条目失败',
      submitted: '建议已提交',
      submittedDescription: '{key} 的建议已提交。',
      filterChanged: '筛选条件已变化，未自动跳转到下一条。',
      movedTo: '已进入 {key}',
      nextFallback: '下一条',
      voteWithdrawn: '已撤回投票',
      voted: '投票成功',
      voteFailed: '投票失败',
      withdrawn: '建议已撤回',
      withdrawFailed: '撤回建议失败',
      finalized: '已定稿',
      finalizedDescription: '导出任务已排队，同步器将在后台推送到配置分支。',
      finalizeFailed: '定稿失败',
      finalRevoked: '定稿已撤回',
      revokeFinalFailed: '撤回定稿失败',
      conflictAccepted: '已接受仓库版本',
      conflictReapplied: '已重新应用平台版本',
      conflictFailed: '解决冲突失败',
      refreshAfterActionFailed: '操作已完成，但刷新条目失败'
    },
    notice: {
      submitted: '建议已提交。',
      lastItem: '建议已提交，已是最后一条。',
      refreshFailed: '建议已提交，但刷新条目失败，未自动前进。'
    },
    confirm: {
      relatedContent: '相关内容',
      compareContent: '对比内容',
      withdraw: {
        title: '撤回这条建议？',
        description: '撤回后该建议不再参与投票统计，且无法恢复。',
        confirm: '撤回建议'
      },
      finalize: {
        title: '采纳这条建议并定稿？',
        description: '该建议将成为当前定稿，并排队推送到配置的仓库分支；现有定稿将被替代。',
        confirm: '采纳并定稿'
      },
      revokeFinal: {
        title: '撤回当前定稿？',
        description: '已推送到仓库的内容不会自动回滚。',
        confirm: '撤回定稿'
      },
      resolveAccept: {
        title: '接受仓库版本？',
        description: '平台定稿将被放弃，以仓库当前内容为准。',
        confirm: '接受仓库版本'
      },
      resolveReapply: {
        title: '重新应用平台版本？',
        description: '将用平台定稿覆盖仓库当前内容，并记录一次同步提交。',
        confirm: '重新应用平台版本'
      },
      missingNode: '（仓库中不存在该节点）',
      noFinalText: '（无平台定稿文本）'
    }
  },
  admin: {
    title: '平台管理',
    refresh: '刷新数据',
    tabs: {
      users: '用户',
      rules: '权限规则',
      grants: '人工授权',
      hostKeys: 'SSH 主机密钥'
    },
    forbiddenTitle: '仅平台管理员可访问',
    forbiddenDescription: '平台管理页用于查看 GitHub 属性、维护平台规则与人工授权，以及固定 SSH 主机密钥。',
    users: {
      search: '搜索用户',
      searchPlaceholder: 'GitHub 登录名或显示名',
      searchButton: '搜索',
      clear: '清空',
      empty: '未找到已登录用户。',
      facts: '属性状态：{status}',
      factsStatus: {
        missing: '未同步',
        ok: '正常',
        partial: '部分获取',
        error: '获取失败'
      },
      uuid: '平台用户 UUID：{id}',
      copyUuid: '复制用户 UUID',
      githubRegistered: 'GitHub 账号注册：{date}',
      emailDomain: '主邮箱域名：{domain}（已验证）',
      emailUnverified: '主邮箱域名：未验证',
      factsSynced: '属性同步：{date}',
      org: '组织 {login}（{id}）',
      team: '团队 {slug}（{id}）',
      noOrgs: '无可见组织或团队'
    },
    rules: {
      scopePlatform: '平台规则',
      scopeProject: '项目规则',
      enabled: '已启用',
      disabled: '已停用',
      version: 'v{version}',
      project: '项目：{id}',
      enable: '启用',
      disable: '停用',
      newTitle: '新增规则',
      newDescription: '规则按 GitHub 账号注册天数、已验证邮箱域名、组织或团队数字 ID 匹配，多个条件之间为“并且”关系。规则不能授予平台管理员。',
      scope: '规则范围',
      projectUuid: '项目 UUID',
      projectUuidPlaceholder: '项目 UUID',
      role: '授予角色',
      create: '创建规则',
      scopeOptions: {
        platform: '平台规则（对所有可访问项目生效）',
        project: '项目规则（仅对一个项目生效）'
      },
      roleOptions: {
        platformReviewer: '平台评审者（全局评审权限）',
        member: '项目成员（可访问受限项目）',
        reviewer: '项目评审者（可评审、定稿）',
        manager: '项目管理者（可管理部件和同步）'
      }
    },
    grants: {
      empty: '暂无有效的人工授权。',
      platformScope: '平台范围',
      projectScope: '项目范围',
      userUuid: '用户 UUID：{id}',
      project: '项目：{name}',
      projectWithId: '（{id}）',
      grantedAt: '授予于 {date}',
      revoke: '撤销',
      newTitle: '新增人工授权',
      newDescription: '人工授权不受 GitHub 属性变化影响，只能由授权人撤销。平台管理员仅可通过人工授权产生。',
      userUuidLabel: '用户 UUID',
      userUuidHint: '可在上方用户列表复制',
      userUuidPlaceholder: '用户 UUID',
      scope: '授权范围',
      role: '授予角色',
      create: '创建人工授权',
      scopeOptions: {
        platform: '平台范围',
        project: '项目范围'
      },
      roleOptions: {
        platformAdmin: '平台管理员（人工授予，谨慎使用）',
        platformReviewer: '平台评审者（所有可访问项目）',
        member: '项目成员',
        reviewer: '项目评审者',
        manager: '项目管理者'
      }
    },
    hostKeys: {
      title: 'SSH 主机密钥固定',
      description: '同步器仅信任预置的 GitHub 官方主机密钥和此处确认过的自建主机密钥。添加前，请通过服务商发布的可信渠道核对 SHA256 指纹，再粘贴对应的 known_hosts 公钥行。',
      empty: '暂无额外固定的自建 SSH 主机密钥。',
      confirmed: '已确认',
      fingerprint: '指纹：{fingerprint} · 确认于 {date}',
      addTitle: '添加已核验的 SSH 主机密钥',
      host: '主机名',
      hostPlaceholder: 'git.example.com',
      port: '端口',
      keyType: '密钥类型',
      fingerprintLabel: 'SHA256 指纹',
      fingerprintHint: '格式为 SHA256:<base64>，来自服务商文档或人工核对',
      fingerprintPlaceholder: 'SHA256:...',
      publicKey: 'known_hosts 公钥 blob（base64）',
      publicKeyPlaceholder: 'AAAAC3NzaC1lZDI1NTE5AAAA...',
      confirm: '确认并固定'
    },
    toast: {
      refreshFailed: '刷新管理数据失败',
      searchFailed: '搜索用户失败',
      ruleConditionRequired: '请至少添加一个规则条件',
      projectUuidRequired: '请填写项目 UUID',
      ruleCreated: '规则已创建',
      ruleCreateFailed: '创建规则失败',
      ruleDisabled: '规则已停用',
      ruleEnabled: '规则已启用',
      ruleUpdateFailed: '更新规则失败',
      userUuidRequired: '请填写用户 UUID',
      grantCreated: '人工授权已创建',
      grantCreateFailed: '创建授权失败',
      grantRevoked: '授权已撤销',
      grantRevokeFailed: '撤销授权失败',
      hostKeyRequired: '请填写主机名、公钥和指纹',
      hostKeyAdded: 'SSH 主机密钥已固定',
      hostKeyFailed: '添加主机密钥失败',
      uuidCopied: '用户 UUID 已复制'
    },
    revokeConfirm: '确认撤销 @{login} 的“{role}”授权？'
  },
  errors: {
    requestFailed: '请求失败，请稍后重试。',
    network: '网络连接失败，请检查网络后重试。',
    status: {
      400: '请求参数有误。',
      401: '登录已过期，请重新登录。',
      403: '没有权限执行此操作。',
      404: '资源不存在或无权访问。',
      409: '资源状态已变化，请刷新后重试。',
      422: '提交的内容不符合要求，请检查后重试。',
      429: '操作过于频繁，请稍后重试。',
      500: '服务暂时不可用，请稍后重试。',
      502: '服务暂时不可用，请稍后重试。',
      503: '服务暂时不可用，请稍后重试。'
    },
    codes: {
      bad_request: '请求参数有误。',
      unauthenticated: '登录已过期，请重新登录。',
      forbidden: '没有权限执行此操作。',
      not_found: '资源不存在或无权访问。',
      rate_limited: '操作过于频繁，请稍后重试。',
      internal_error: '服务暂时不可用，请稍后重试。',
      route_not_found: '接口不存在。',
      conflict: '资源已存在或发生冲突。',
      idempotency_conflict: '请求已处理，请勿重复提交。',
      component_changed: '部件远程地址已变更，请刷新后重试。',
      conflict_changed: '冲突状态已变化，请刷新后重试。',
      conflict_resolved: '该冲突已解决。',
      credential_scheme_mismatch: '凭据类型与远程地址协议不匹配。',
      duplicate_locale: '语言重复。',
      duplicate_repo_path: '仓库路径重复。',
      finalization_not_active: '只能撤回当前生效的定稿。',
      invalid_branch: '分支名称无效。',
      invalid_credential_payload: 'SSH 密钥凭据由服务端生成，无需填写令牌或用户名。',
      invalid_credential_type: '凭据类型无效。',
      invalid_datetime: '时间格式无效。',
      invalid_description: '描述不能超过 4000 个字符。',
      invalid_expiry: '过期时间必须晚于发布时间。',
      invalid_files: '语言文件映射数量应为 1 至 64 条。',
      invalid_finalize_mode: '定稿方式无效。',
      invalid_fingerprint: '指纹格式应为 SHA256:<base64>。',
      invalid_grant: '授权范围与角色组合无效。',
      invalid_host: '主机名应为小写 DNS 域名，且不能为 localhost。',
      invalid_key_type: '不支持该 SSH 主机密钥类型。',
      invalid_limits: '投票或同步参数超出允许范围。',
      invalid_locale: '语言标签无效。',
      invalid_name: '名称长度应为 1 至 120 个字符。',
      invalid_port: '端口应在 1 至 65535 之间。',
      invalid_public_key: '公钥应为 known_hosts 条目中的 base64 公钥 blob。',
      invalid_reason: '原因不能超过 1000 个字符。',
      invalid_reference_locale: '参考语言不能与源语言相同。',
      invalid_remote_url: '远程地址应为安全的公开 https 或 ssh Git 地址。',
      invalid_repo_path: '仓库路径应为安全的相对路径。',
      invalid_resolution: '冲突处理方式无效。',
      invalid_rule: '规则配置无效。',
      invalid_rule_scope: '规则范围与项目 ID 不匹配。',
      invalid_rule_target: '该范围不能授予所选角色。',
      invalid_target_locale: '目标语言未在项目中启用。',
      invalid_target_locales: '目标语言配置无效。',
      invalid_text: '文本内容不符合要求。',
      invalid_token: '令牌应为 1 至 8192 个非空白字符。',
      invalid_translations: '术语译法不能超过 64 条。',
      invalid_username: '用户名无效。',
      invalid_visibility: '可见性设置无效。',
      locale_not_mapped: '资源组未映射该目标语言文件。',
      missing_source_file: '资源组必须映射源语言文件。',
      path_already_mapped: '该仓库路径已被映射。',
      project_not_found: '项目不存在或已停用。',
      round_closed: '本轮次已截止。',
      round_finalized: '本轮次已定稿。',
      round_not_open: '本轮次当前不可定稿。',
      rule_version_conflict: '规则已变更，请刷新后重试。',
      self_vote_not_allowed: '不能给自己的建议投票。',
      source_changed: '原文已变更，请刷新后重试。',
      source_not_mapped: '资源组未映射源语言文件。',
      stale_source: '原文已变更，该建议无法定稿。',
      suggestion_finalized: '该建议已定稿。',
      suggestion_invalidated: '该建议已作废。',
      suggestion_unavailable: '该建议已撤回、作废或不属于本轮次。',
      sync_paused: '该部件已暂停同步。',
      unit_orphaned: '该条目已废弃。',
      unknown_locale: '该语言未在项目中配置。',
      user_not_found: '目标用户尚未登录过平台。'
    }
  }
} as const

export type MessageTree = typeof zhCN
