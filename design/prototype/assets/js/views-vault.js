/* 静匣 StillVault · 主工作区、搜索、表单与生成器 */
'use strict';

/* ================= P-03 主工作区 ================= */
function viewVault(p) {
  ensureSelection();
  if (p.get && p.get('state') === 'adjusted') {
    S.ui.gen.len = 32;
    S.ui.gen.symbols = true;
    S.ui.gen.exclude = true;
    S.ui.gen.value = '';
  }
  var systems = getSystems();
  var ctx = selectedContext();
  var empty = !S.db.systems.length;

  var sidebar =
    '<aside class="pane pane-systems">' +
      '<div class="pane-hd"><span class="ph-title">系统</span><span class="ph-count">' + S.db.systems.length + '</span>' +
        '<div class="ph-actions"><button class="icon-btn" data-act="open-new-system" title="新建系统（Ctrl+N）" aria-label="新建系统">' + icon('plus') + '</button></div>' +
      '</div>' +
      '<div class="filter-row">' +
        '<select class="select grow" id="typeFilter" aria-label="按类型筛选">' +
          '<option' + (S.ui.filterType === '全部类型' ? ' selected' : '') + '>全部类型</option>' +
          SYSTEM_TYPES.map(function (t) {
            return '<option' + (S.ui.filterType === t.name ? ' selected' : '') + '>' + t.name + '</option>';
          }).join('') +
        '</select>' +
        '<button class="icon-btn" data-act="sort-systems" title="按名称排序" aria-label="按名称排序">' + icon('sort') + '</button>' +
      '</div>' +
      '<div class="pane-scroll" id="sysList">' +
        (systems.length ? systems.map(function (s) {
          var m = typeMeta(s.type);
          return '<div class="sys-row' + (s.id === S.ui.sysId ? ' is-active' : '') + '" role="button" tabindex="0" ' +
            'data-act="select-system" data-id="' + s.id + '" data-ctx="system">' +
            '<span class="ti">' + icon(m.icon) + '</span>' +
            '<span class="sys-txt"><span class="sys-name">' + esc(s.name) + '</span>' +
              '<span class="sys-meta">' + esc(s.type) + ' · ' + (s.envs.length) + ' 个环境</span></span>' +
            '<span class="cnt" title="账号数">' + accountCount(s) + '</span>' +
          '</div>';
        }).join('') :
          (S.db.systems.length ?
            '<div class="empty" style="padding:24px 14px;min-height:0">' +
              '<div class="em-icon">' + icon('filter') + '</div>' +
              '<h3>没有匹配的系统</h3><p>当前类型筛选下没有结果。</p>' +
              '<button class="btn btn-sm" data-act="clear-filter">显示全部</button>' +
            '</div>' :
            '<div class="empty" style="padding:24px 14px;min-height:0">' +
              '<div class="em-icon">' + icon('box') + '</div>' +
              '<h3>还没有系统</h3><p>系统可以是软件、数据库、网站、服务器或公共盘。</p>' +
              '<button class="btn btn-sm" data-act="open-new-system">' + icon('plus') + '新建系统</button>' +
            '</div>')) +
      '</div>' +
    '</aside>';

  var main;
  if (empty) {
    main =
      '<main class="pane pane-main">' +
        '<div class="main-scroll" style="display:flex;align-items:center;justify-content:center">' +
          '<div class="empty" style="max-width:400px">' +
            '<div class="em-icon">' + icon('vault') + '</div>' +
            '<h3>密码库还是空的</h3>' +
            '<p>先建立一个「系统」，再为它添加环境与账号。一个系统可以有多套环境，每套环境下可以放多个账号。</p>' +
            '<button class="btn btn-primary" data-act="open-new-system">' + icon('plus') + '新建第一个系统</button>' +
            '<div class="model-steps">' +
              '<span><b>1</b> 系统</span>' + icon('chevron-right') +
              '<span><b>2</b> 环境</span>' + icon('chevron-right') +
              '<span><b>3</b> 账号</span>' +
            '</div>' +
          '</div>' +
        '</div>' +
      '</main>';
  } else if (!ctx.sys) {
    main = '<main class="pane pane-main"><div class="empty"><h3>没有匹配的系统</h3><p>当前类型筛选没有结果。</p>' +
      '<button class="btn btn-sm" data-act="clear-filter">显示全部类型</button></div></main>';
  } else {
    var sys = ctx.sys;
    var groups = (sys.envs || []).map(function (env) {
      return '<section class="env-group">' +
        '<div class="env-hd" data-ctx="env" data-id="' + env.id + '">' +
          envChip(env) +
          (env.host ? '<span class="env-host">' + esc(env.host) + '</span>' : '') +
          '<span class="env-count">' + (env.accounts || []).length + ' 个账号</span>' +
          '<div class="env-actions">' +
            '<button class="icon-btn" data-act="open-new-account" data-env="' + env.id + '" title="在此环境新建账号" aria-label="新建账号">' + icon('plus') + '</button>' +
            '<button class="icon-btn" data-act="env-menu" data-id="' + env.id + '" title="环境操作" aria-label="环境操作">' + icon('more') + '</button>' +
          '</div>' +
        '</div>' +
        ((env.accounts || []).length ?
          '<div class="acct-head"><span>账号</span><span>地址</span><span>更新</span><span style="text-align:right">操作</span></div>' +
          env.accounts.map(function (a) {
            var active = a.id === S.ui.accId;
            return '<div class="acct-row' + (active ? ' is-active' : '') + '" role="button" tabindex="0" ' +
              'data-act="select-account" data-id="' + a.id + '" data-env="' + env.id + '" data-ctx="account">' +
              '<span class="a-main"><span class="a-user"><span>' + esc(a.username) + '</span></span>' +
                '<span class="a-role">' + esc(a.role || '') + '</span></span>' +
              '<span class="a-cell addr" title="' + esc(a.url || '') + '">' + (a.url ? esc(a.url) : '—') + '</span>' +
              '<span class="a-cell">' + esc((a.updated || '').slice(5)) + '</span>' +
              '<span class="a-ops">' +
                '<button class="icon-btn" data-act="copy-user" data-id="' + a.id + '" title="复制用户名" aria-label="复制用户名">' + icon('user') + '</button>' +
                '<button class="icon-btn" data-act="copy-pw" data-id="' + a.id + '" title="复制密码" aria-label="复制密码">' + icon('copy') + '</button>' +
                '<button class="icon-btn" data-act="acc-menu" data-id="' + a.id + '" title="更多操作" aria-label="更多操作">' + icon('more') + '</button>' +
              '</span>' +
            '</div>';
          }).join('') :
          '<div class="env-empty">' +
            '<span class="small muted">这个环境还没有账号</span>' +
            '<button class="linkbtn" data-act="open-new-account" data-env="' + env.id + '">新建账号</button>' +
          '</div>') +
      '</section>';
    }).join('');

    if (!sys.envs.length) {
      groups = '<div class="empty" style="min-height:280px">' +
        '<div class="em-icon">' + icon('folder') + '</div>' +
        '<h3>「' + esc(sys.name) + '」还没有环境</h3>' +
        '<p>环境用来区分生产、测试、开发等不同用途，账号必须归属于某个环境，这样可以避免把生产密码用到测试库。</p>' +
        '<button class="btn btn-primary" data-act="open-new-env">' + icon('plus') + '新建环境</button>' +
      '</div>';
    }

    main =
      '<main class="pane pane-main">' +
        '<div class="system-hd">' +
          '<div class="sh-top">' +
            '<h1>' + esc(sys.name) + '</h1>' + typeChip(sys.type) +
            '<div class="sh-actions">' +
              '<button class="btn btn-sm" data-act="open-new-env">' + icon('plus') + '环境</button>' +
              '<button class="icon-btn" data-act="open-edit-system" title="编辑系统" aria-label="编辑系统">' + icon('edit') + '</button>' +
              '<button class="icon-btn" data-act="system-menu" title="更多" aria-label="更多系统操作">' + icon('more') + '</button>' +
            '</div>' +
          '</div>' +
          '<div class="sh-sub"><span>' + sys.envs.length + ' 个环境</span><span>·</span><span>' + accountCount(sys) + ' 个账号</span>' +
            '<span>·</span><span>更新于 ' + esc((sys.updated || S.db.vault.updatedAt).slice(0, 10)) + '</span></div>' +
          (sys.notes ? '<div class="sh-notes">' + esc(sys.notes) + '</div>' : '') +
        '</div>' +
        '<div class="main-scroll">' + groups + '</div>' +
      '</main>';
  }

  var detail = viewDetail(ctx);

  var body = '<div class="appbody">' +
    '<div class="cmdbar">' +
      '<div class="searchbox">' + icon('search') +
        '<input id="vaultSearch" placeholder="搜索系统、环境、账号…" aria-label="全局搜索">' +
        '<span class="kbd">Ctrl+F</span>' +
      '</div>' +
      '<button class="btn btn-primary" data-act="open-new-system">' + icon('plus') + '新建系统</button>' +
      '<button class="btn" data-act="open-generator">' + icon('key') + '生成密码</button>' +
      '<span class="spacer"></span>' +
      '<button class="icon-btn" data-act="go" data-route="/backup" title="备份与恢复" aria-label="备份与恢复">' + icon('download') + '</button>' +
      '<button class="icon-btn" data-act="go" data-route="/settings" title="设置" aria-label="设置">' + icon('settings') + '</button>' +
      '<button class="icon-btn" data-act="go" data-route="/about" title="关于与安全说明" aria-label="关于">' + icon('info') + '</button>' +
    '</div>' +
    '<div class="workspace">' + sidebar + main + detail + '</div>' +
  '</div>';

  var modal = '';
  if (p.get('gen')) modal = generatorDialogHtml();
  return appFrame(body) + modal;
}

function viewDetail(ctx) {
  if (!ctx.acc) {
    return '<aside class="pane pane-detail">' +
      '<div class="detail-hd"><span class="dh-title">账号详情</span></div>' +
      '<div class="detail-scroll" style="display:flex;align-items:center;justify-content:center">' +
        '<div class="empty" style="min-height:0;padding:20px">' +
          '<div class="em-icon">' + icon('key') + '</div>' +
          '<h3>' + (S.db.systems.length ? '未选择账号' : '还没有账号') + '</h3>' +
          '<p>' + (S.db.systems.length ? '在中间列表选择一个账号，查看详情并复制用户名或密码。' : '创建系统与环境后，账号详情会显示在这里。') + '</p>' +
        '</div>' +
      '</div>' +
    '</aside>';
  }
  var acc = ctx.acc, env = ctx.env, sys = ctx.sys;
  var revealed = S.ui.revealed === acc.id;
  var st = strengthOf(acc.password);
  var segs = '';
  for (var i = 0; i < 4; i++) segs += '<i class="' + (i < st.score ? 'on' : '') + '"></i>';

  return '<aside class="pane pane-detail" id="secretDetail">' +
    '<div class="detail-hd"><span class="dh-title">账号详情</span>' +
      '<div class="ph-actions">' +
        '<button class="icon-btn" data-act="open-edit-account" title="编辑账号" aria-label="编辑账号">' + icon('edit') + '</button>' +
        '<button class="icon-btn" data-act="account-menu" title="更多" aria-label="更多账号操作">' + icon('more') + '</button>' +
      '</div>' +
    '</div>' +
    '<div class="detail-scroll">' +
      '<div class="detail-crumb"><span>' + esc(sys.name) + '</span>' + icon('chevron-right') + '<span>' + esc(env.name) + '</span>' + icon('chevron-right') + '<span>账号</span></div>' +
      '<div class="detail-name">' + esc(acc.username) + '</div>' +
      '<div class="detail-role">' + esc(acc.role || '') + '</div>' +

      '<div class="secret-card" style="margin:0 0 12px">' +
        '<div class="sc-label">' + icon('lock') + '密码 · 已加密存储</div>' +
        '<div class="secret-line">' +
          '<span class="secret-val ' + (revealed ? '' : 'is-masked') + '" id="pwText">' + (revealed ? esc(acc.password) : maskText(acc.password)) + '</span>' +
          '<button class="icon-btn" data-act="toggle-pw" title="' + (revealed ? '隐藏密码' : '显示密码 10 秒') + '" aria-label="' + (revealed ? '隐藏密码' : '显示密码') + '">' + icon(revealed ? 'eye-off' : 'eye') + '</button>' +
          '<button class="icon-btn" data-act="copy-pw" data-id="' + acc.id + '" title="复制密码" aria-label="复制密码">' + icon('copy') + '</button>' +
        '</div>' +
        '<div class="strength"><span class="meter ' + st.cls + '">' + segs + '</span><span>' + st.label + '</span>' +
          (revealed ? '<span style="margin-left:auto;color:var(--text-3)">10 秒后自动遮罩</span>' : '') + '</div>' +
      '</div>' +

      '<div class="detail-actions">' +
        '<button class="btn btn-primary btn-block" data-act="copy-pw" data-id="' + acc.id + '">' + icon('copy') + '复制密码</button>' +
        '<button class="btn btn-block" data-act="copy-user" data-id="' + acc.id + '">' + icon('user') + '复制用户名</button>' +
      '</div>' +

      '<div class="kv">' +
        '<div class="kv-row"><span class="k">地址</span><span class="v">' + (acc.url ? esc(acc.url) : '<span class="muted">未填写</span>') + '</span></div>' +
        '<div class="kv-row"><span class="k">端口</span><span class="v">' + (acc.port ? esc(acc.port) : '<span class="muted">未填写</span>') + '</span></div>' +
        '<div class="kv-row"><span class="k">环境</span><span class="v">' + envChip(env) + '</span></div>' +
      '</div>' +
      (acc.notes ? '<div class="kv-notes">' + esc(acc.notes) + '</div>' : '') +
      '<div class="detail-meta">密码更新于 ' + esc(acc.updated || '—') + '<br>所属：' + esc(sys.name) + ' / ' + esc(env.name) + '<br>条目 ID ' + esc(acc.id) + '</div>' +
    '</div>' +
    '<div class="detail-foot"><span class="small">显示密码会在 10 秒后自动复原</span></div>' +
  '</aside>';
}

/* ================= 表单：系统 ================= */
function systemDialog(p) {
  var mode = S.route.path.split('/')[2] || 'new';
  var ctx = selectedContext();
  var sys = (mode === 'edit' || mode === 'delete') && ctx.sys ? ctx.sys : { name: '', type: '其他', notes: '' };
  var state = p.get('state') || '';

  if (mode === 'delete') {
    var envCount = (ctx.sys.envs || []).length;
    var accCount = ctx.sys ? accountCount(ctx.sys) : 0;
    return '<div class="scrim" id="scrim"><section class="dialog is-narrow" role="dialog" aria-modal="true" aria-labelledby="dlgTitle">' +
      '<header class="dialog-hd"><div><h2 id="dlgTitle">删除系统</h2></div>' +
        '<button class="icon-btn" data-act="close-modal" aria-label="关闭">' + icon('x') + '</button></header>' +
      '<div class="dialog-bd">' +
        '<div class="danger-block">' + icon('alert') + '<div>' +
          '<div class="db-title">将删除「' + esc(ctx.sys ? ctx.sys.name : '') + '」及其全部内容</div>' +
          '<ul><li>' + envCount + ' 个环境，' + accCount + ' 个账号会被一并删除；</li>' +
          '<li>删除后无法从应用内撤销（回收站将在后续版本提供）；</li>' +
          '<li>删除前会自动生成一份快照备份，可在「备份与恢复」中找回。</li></ul>' +
        '</div></div>' +
        '<div class="field"><label class="label" for="dangerInput">请输入系统名 <b>' + esc(ctx.sys ? ctx.sys.name : '') + '</b> 以确认</label>' +
          '<input class="input" id="dangerInput" autocomplete="off" spellcheck="false" placeholder="' + esc(ctx.sys ? ctx.sys.name : '') + '" data-autofocus>' +
          '<div class="field-help">名称需完全一致，包括空格与大小写。</div></div>' +
      '</div>' +
      '<footer class="dialog-ft"><button class="btn" data-act="close-modal">取消</button>' +
        '<button class="btn btn-danger" id="dangerOk" data-act="delete-system" disabled>删除此系统</button></footer>' +
    '</section></div>';
  }

  return '<div class="scrim" id="scrim"><section class="dialog" role="dialog" aria-modal="true" aria-labelledby="dlgTitle">' +
    '<header class="dialog-hd"><div><h2 id="dlgTitle">' + (mode === 'edit' ? '编辑系统' : '新建系统') + '</h2>' +
      '<div class="sub">系统是最高一级条目，例如一个软件、数据库、网站或服务器。</div></div>' +
      '<button class="icon-btn" data-act="close-modal" aria-label="关闭">' + icon('x') + '</button></header>' +
    '<div class="dialog-bd">' +
      '<div class="field"><label class="label" for="sysName">名称 <span class="req">*</span></label>' +
        '<input class="input' + (state === 'error' ? ' is-error' : '') + '" id="sysName" maxlength="100" value="' + esc(sys.name) + '" placeholder="例如：订单库 MySQL" data-autofocus>' +
        '<div class="field-error' + (state === 'error' ? ' is-on' : '') + '" id="sysNameErr">' + icon('alert') + '<span>请输入系统名称（1–100 个字符）。</span></div>' +
        (state === 'dup' ? '<div class="field-error is-on">' + icon('alert') + '<span>已存在同名系统。可以继续保存，但建议在名称中区分用途。</span></div>' : '') +
      '</div>' +
      '<div class="field"><label class="label" for="sysType">类型</label>' +
        '<select class="select" id="sysType">' + SYSTEM_TYPES.map(function (t) {
          return '<option' + (sys.type === t.name ? ' selected' : '') + '>' + t.name + '</option>';
        }).join('') + '</select>' +
        '<div class="field-help">类型只用于筛选与图标，不会限制账号字段。</div>' +
      '</div>' +
      '<div class="field"><label class="label" for="sysNotes">备注 <span class="hint">选填 · 最多 4000 字符</span></label>' +
        '<textarea class="textarea" id="sysNotes" rows="3" placeholder="例如：核心交易库，变更需走审批">' + esc(sys.notes) + '</textarea>' +
      '</div>' +
    '</div>' +
    '<footer class="dialog-ft"><span class="left">按 Esc 取消</span>' +
      '<button class="btn" data-act="close-modal">取消</button>' +
      '<button class="btn btn-primary" data-act="save-system" data-mode="' + mode + '">' + (mode === 'edit' ? '保存更改' : '创建系统') + '</button>' +
    '</footer></section></div>';
}

/* ================= 表单：环境 ================= */
function envDialog(p) {
  var mode = S.route.path.split('/')[2] || 'new';
  var ctx = selectedContext();
  var env = (mode === 'edit' || mode === 'delete') && ctx.env ? ctx.env : { name: '', preset: '生产', host: '', notes: '' };
  var state = p.get('state') || '';
  var sysName = ctx.sys ? ctx.sys.name : '未选择系统';

  if (mode === 'delete') {
    return '<div class="scrim" id="scrim"><section class="dialog is-narrow" role="dialog" aria-modal="true">' +
      '<header class="dialog-hd"><div><h2>删除环境</h2><div class="sub">' + esc(sysName) + '</div></div>' +
        '<button class="icon-btn" data-act="close-modal" aria-label="关闭">' + icon('x') + '</button></header>' +
      '<div class="dialog-bd">' +
        '<div class="danger-block">' + icon('alert') + '<div>' +
          '<div class="db-title">将删除环境「' + esc(ctx.env ? ctx.env.name : '') + '」</div>' +
          '<ul><li>该环境下的 ' + (ctx.env ? ctx.env.accounts.length : 0) + ' 个账号会被一并删除；</li>' +
            '<li>系统「' + esc(sysName) + '」与其他环境不受影响；</li>' +
            '<li>删除前会自动生成快照备份。</li></ul>' +
        '</div></div>' +
        '<div class="notice notice-neutral">' + icon('info') + '<div>如果只是想停用，可以先把环境改名，例如加上「已停用」前缀。</div></div>' +
      '</div>' +
      '<footer class="dialog-ft"><button class="btn" data-act="close-modal">取消</button>' +
        '<button class="btn btn-danger" data-act="delete-env">删除此环境</button></footer>' +
    '</section></div>';
  }

  var chips = ENV_PRESETS.map(function (m) {
    return '<label class="preset-chip chip-env-' + m.cls + '">' +
      '<input type="radio" name="envPreset" value="' + m.name + '"' + (env.preset === m.name ? ' checked' : '') + '>' +
      icon(m.icon) + m.name + '</label>';
  }).join('');

  return '<div class="scrim" id="scrim"><section class="dialog" role="dialog" aria-modal="true">' +
    '<header class="dialog-hd"><div><h2>' + (mode === 'edit' ? '编辑环境' : '新建环境') + '</h2>' +
      '<div class="sub">' + esc(sysName) + ' · 环境决定账号的使用场景</div></div>' +
      '<button class="icon-btn" data-act="close-modal" aria-label="关闭">' + icon('x') + '</button></header>' +
    '<div class="dialog-bd">' +
      '<div class="field"><label class="label">类型预设</label>' +
        '<div class="preset-chips">' + chips + '</div>' +
        '<div class="field-help">预设只用于名称与图标提示，可改为自定义名称。环境类型始终以文字与图标同时呈现。</div>' +
      '</div>' +
      '<div class="field"><label class="label" for="envName">环境名称 <span class="req">*</span></label>' +
        '<input class="input' + (state === 'dup' ? ' is-error' : '') + '" id="envName" maxlength="50" value="' + esc(env.name) + '" placeholder="例如：生产" data-autofocus>' +
        '<div class="field-error' + (state === 'dup' ? ' is-on' : '') + '" id="envNameErr">' + icon('alert') +
          '<span>同一系统下已存在名为「' + esc(env.name || '生产') + '」的环境，请换一个名称。</span></div>' +
        '<div class="field-help">同一系统内环境名称必须唯一（不区分大小写）。</div>' +
      '</div>' +
      '<div class="field"><label class="label" for="envHost">地址 / 主机 <span class="hint">选填</span></label>' +
        '<input class="input mono" id="envHost" maxlength="500" value="' + esc(env.host) + '" placeholder="例如：db-prod.orders.internal:3306">' +
      '</div>' +
      '<div class="field"><label class="label" for="envNotes">备注 <span class="hint">选填</span></label>' +
        '<textarea class="textarea" id="envNotes" rows="2" placeholder="例如：仅内网白名单可连">' + esc(env.notes) + '</textarea>' +
      '</div>' +
    '</div>' +
    '<footer class="dialog-ft"><span class="left">按 Esc 取消</span>' +
      '<button class="btn" data-act="close-modal">取消</button>' +
      '<button class="btn btn-primary" data-act="save-env" data-mode="' + mode + '">' + (mode === 'edit' ? '保存更改' : '创建环境') + '</button>' +
    '</footer></section></div>';
}

/* ================= 表单：账号 ================= */
function accountDialog(p) {
  var mode = S.route.path.split('/')[2] || 'new';
  var ctx = selectedContext();
  var acc = (mode === 'edit' || mode === 'delete') && ctx.acc ? ctx.acc : { username: '', password: '', url: '', port: '', notes: '', role: '' };
  var state = p.get('state') || '';
  var targetEnv = findEnv(ctx.sys, S.ui.envId) || ctx.env;
  var sysName = ctx.sys ? ctx.sys.name : '未选择系统';
  var envName = targetEnv ? targetEnv.name : '未选择环境';

  if (mode === 'delete') {
    return '<div class="scrim" id="scrim"><section class="dialog is-narrow" role="dialog" aria-modal="true">' +
      '<header class="dialog-hd"><div><h2>删除账号</h2><div class="sub">' + esc(sysName) + ' / ' + esc(envName) + '</div></div>' +
        '<button class="icon-btn" data-act="close-modal" aria-label="关闭">' + icon('x') + '</button></header>' +
      '<div class="dialog-bd">' +
        '<div class="danger-block">' + icon('alert') + '<div>' +
          '<div class="db-title">将删除账号「' + esc(acc.username) + '」</div>' +
          '<ul><li>该账号的用户名、密码与备注将被永久删除；</li>' +
            '<li>所属系统与环境不受影响；</li>' +
            '<li>删除前会自动生成快照备份。</li></ul>' +
        '</div></div>' +
      '</div>' +
      '<footer class="dialog-ft"><button class="btn" data-act="close-modal">取消</button>' +
        '<button class="btn btn-danger" data-act="delete-account">删除账号</button></footer>' +
    '</section></div>';
  }

  var longUrl = state === 'long';
  var errUser = state === 'error';

  return '<div class="scrim" id="scrim"><section class="dialog is-wide" role="dialog" aria-modal="true">' +
    '<header class="dialog-hd"><div><h2>' + (mode === 'edit' ? '编辑账号' : '新建账号') + '</h2>' +
      '<div class="sub">账号必须归属于一个系统与环境</div></div>' +
      '<button class="icon-btn" data-act="close-modal" aria-label="关闭">' + icon('x') + '</button></header>' +
    '<div class="dialog-bd">' +
      '<div class="dialog-ctx">' + icon('database') + '<span>' + esc(sysName) + '</span>' + icon('chevron-right') +
        (targetEnv ? envChip(targetEnv) : '<span class="muted">无环境</span>') +
        '<span class="muted" style="margin-left:auto">保存后立即加密落库</span></div>' +
      '<div class="field"><label class="label" for="accUser">用户名 <span class="req">*</span></label>' +
        '<input class="input' + (errUser ? ' is-error' : '') + '" id="accUser" maxlength="200" value="' + esc(acc.username) + '" placeholder="例如：app_rw" data-autofocus>' +
        '<div class="field-error' + (errUser ? ' is-on' : '') + '" id="accUserErr">' + icon('alert') + '<span>请输入用户名（最多 200 个字符）。</span></div>' +
      '</div>' +
      '<div class="field"><label class="label" for="accPw">密码 <span class="req">*</span></label>' +
        '<div class="input-group">' +
          '<div class="input-affix grow">' +
            '<input class="input mono' + (errUser ? ' is-error' : '') + '" id="accPw" type="password" value="' + esc(acc.password) + '" autocomplete="new-password" placeholder="输入或生成密码">' +
            '<button class="icon-btn" data-act="toggle-input-pw" data-target="accPw" aria-label="显示密码">' + icon('eye') + '</button>' +
          '</div>' +
          '<button class="btn" data-act="open-gen-in-form">' + icon('key') + '生成</button>' +
        '</div>' +
        '<div class="field-error' + (errUser ? ' is-on' : '') + '" id="accPwErr">' + icon('alert') + '<span>请输入密码。</span></div>' +
        '<div class="field-help">保存后立即加密；显示状态在失焦、切页或锁定后自动复原。</div>' +
      '</div>' +
      '<div class="form-2col">' +
        '<div class="field"><label class="label" for="accUrl">地址 <span class="hint">选填</span></label>' +
          '<input class="input' + (longUrl ? ' is-error' : '') + '" id="accUrl" value="' + esc(longUrl ? 'https://db-prod.orders.internal/' + new Array(11).join('very-long-path-segment-') : acc.url) + '" placeholder="https:// 或主机名">' +
          (longUrl ? '<div class="field-error is-on">' + icon('alert') + '<span>地址不能超过 500 个字符（当前 580）。</span></div>' : '') +
        '</div>' +
        '<div class="field"><label class="label" for="accPort">端口 <span class="hint">选填</span></label>' +
          '<input class="input" id="accPort" inputmode="numeric" maxlength="5" value="' + esc(acc.port) + '" placeholder="1–65535">' +
        '</div>' +
      '</div>' +
      '<div class="field"><label class="label" for="accNotes">备注 <span class="hint">选填 · 多行</span></label>' +
        '<textarea class="textarea" id="accNotes" rows="3" placeholder="例如：仅报表使用，禁止执行写操作">' + esc(acc.notes) + '</textarea>' +
      '</div>' +
    '</div>' +
    '<footer class="dialog-ft"><span class="left">密码默认遮罩显示</span>' +
      '<button class="btn" data-act="close-modal">取消</button>' +
      '<button class="btn btn-primary" data-act="save-account" data-mode="' + mode + '">' + (mode === 'edit' ? '保存更改' : '创建账号') + '</button>' +
    '</footer></section></div>';
}

/* ================= P-07 密码生成器 ================= */
function generatorDialogHtml(extra) {
  var cfg = S.ui.gen;
  if (!cfg.value) cfg.value = genPassword(cfg);
  var st = strengthOf(cfg.value);
  var segs = '';
  for (var i = 0; i < 4; i++) segs += '<i class="' + (i < st.score ? 'on' : '') + '"></i>';
  return '<div class="scrim" id="' + (extra ? 'genScrim' : 'scrim') + '"' + (extra ? ' style="z-index:70"' : '') + '><section class="dialog" role="dialog" aria-modal="true">' +
    '<header class="dialog-hd"><div><h2>密码生成器</h2>' +
      '<div class="sub">使用操作系统密码学随机源，不联网、不记录生成历史</div></div>' +
      '<button class="icon-btn" data-act="close-gen" aria-label="关闭">' + icon('x') + '</button></header>' +
    '<div class="dialog-bd">' +
      '<div class="gen-preview" id="genPreview">' + esc(cfg.value) + '</div>' +
      '<div class="strength" style="margin-top:8px"><span class="meter ' + st.cls + '">' + segs + '</span>' +
        '<span>强度：<b>' + st.label + '</b></span><span class="muted" style="margin-left:auto;font-size:11px">' + cfg.value.length + ' 个字符</span></div>' +
      '<div class="gen-sep"></div>' +
      '<div class="field"><label class="label" for="genLen">长度</label>' +
        '<div class="gen-len"><input type="range" class="range" id="genLen" min="12" max="64" value="' + cfg.len + '">' +
          '<span class="num" id="genLenNum">' + cfg.len + '</span></div>' +
        '<div class="field-help">建议 20 位以上。长度只影响随机组合数量，不替代字符多样性。</div>' +
      '</div>' +
      '<div class="gen-grid">' +
        '<label class="gen-opt"><input type="checkbox" id="genUpper"' + (cfg.upper ? ' checked' : '') + '>大写字母 A–Z</label>' +
        '<label class="gen-opt"><input type="checkbox" id="genLower"' + (cfg.lower ? ' checked' : '') + '>小写字母 a–z</label>' +
        '<label class="gen-opt"><input type="checkbox" id="genDigits"' + (cfg.digits ? ' checked' : '') + '>数字 0–9</label>' +
        '<label class="gen-opt"><input type="checkbox" id="genSymbols"' + (cfg.symbols ? ' checked' : '') + '>符号 !@#$%^&*</label>' +
      '</div>' +
      '<label class="gen-opt" style="margin-top:4px"><input type="checkbox" id="genExclude"' + (cfg.exclude ? ' checked' : '') + '>排除易混字符 0 O 1 l I</label>' +
      '<div class="notice notice-neutral" style="margin-top:12px">' + icon('info') +
        '<div>生成的密码不会自动复制，也不会写入任何日志。采用后请及时保存到账号条目中。</div></div>' +
    '</div>' +
    '<footer class="dialog-ft"><span class="left">Ctrl+G 重新生成</span>' +
      '<button class="btn" data-act="close-gen">取消</button>' +
      '<button class="btn" data-act="gen-copy">' + icon('copy') + '复制</button>' +
      (extra
        ? '<button class="btn btn-primary" data-act="gen-use">' + icon('key') + '使用此密码</button>'
        : '<button class="btn btn-primary" data-act="gen-regenerate">' + icon('refresh') + '重新生成</button>') +
    '</footer></section></div>';
}

/* ================= P-08 全局搜索 ================= */
function highlight(text, qq) {
  var raw = String(text || '');
  if (!qq) return esc(raw);
  var lower = raw.toLowerCase(), ql = qq.toLowerCase();
  var out = '', i = 0;
  while (true) {
    var idx = lower.indexOf(ql, i);
    if (idx < 0) { out += esc(raw.slice(i)); break; }
    out += esc(raw.slice(i, idx)) + '<mark>' + esc(raw.slice(idx, idx + qq.length)) + '</mark>';
    i = idx + qq.length;
  }
  return out;
}

function collectResults(qq, scope) {
  var groups = [];
  var total = 0;
  (S.db.systems || []).forEach(function (sys) {
    var items = [];
    var dead = function (t) { return t.toLowerCase().indexOf(qq.toLowerCase()) >= 0; };
    if ((scope === 'all' || scope === 'system') && (dead(sys.name) || dead(sys.notes || ''))) {
      items.push({ kind: 'system', sys: sys, title: sys.name, note: sys.notes || '', env: null, acc: null });
    }
    (sys.envs || []).forEach(function (env) {
      if ((scope === 'all' || scope === 'env') && (dead(env.name) || dead(env.host || '') || dead(env.notes || ''))) {
        items.push({ kind: 'env', sys: sys, env: env, title: env.name, note: env.host || '', acc: null });
      }
      (env.accounts || []).forEach(function (acc) {
        if (scope !== 'all' && scope !== 'account') return;
        if (dead(acc.username) || dead(acc.url || '') || dead(acc.notes || '') || dead(acc.role || '')) {
          items.push({ kind: 'account', sys: sys, env: env, acc: acc, title: acc.username, note: [acc.role, acc.url].filter(Boolean).join(' · ') });
        }
      });
    });
    if (items.length) { groups.push({ sys: sys, items: items }); total += items.length; }
  });
  return { groups: groups, total: total };
}

function searchResultsHtml(qq, scope) {
  var res = qq.trim() ? collectResults(qq.trim(), scope) : { groups: [], total: 0 };
  if (!qq.trim()) {
    return '<div class="empty" style="min-height:320px">' +
      '<div class="em-icon">' + icon('search') + '</div>' +
      '<h3>搜索你的密码库</h3>' +
      '<p>支持系统名、环境名、账号、用户名、地址与备注。为保护安全，密码内容不参与搜索，也不会出现在结果中。</p>' +
      '<div class="kbd-tip"><span><kbd>↑</kbd><kbd>↓</kbd> 选择</span><span><kbd>Enter</kbd> 打开</span><span><kbd>Esc</kbd> 返回</span></div>' +
    '</div>';
  }
  if (!res.total) {
    return '<div class="empty" style="min-height:300px">' +
      '<div class="em-icon">' + icon('search') + '</div>' +
      '<h3>没有找到「' + esc(qq) + '」</h3>' +
      '<p>可以尝试更短的关键词，或换用系统名、用户名、主机地址搜索。检查是否选择了过窄的搜索范围。</p>' +
      '<button class="btn btn-sm" data-act="search-clear">清除关键词</button>' +
    '</div>';
  }
  return '<div class="results">' +
    '<div class="result-count">共 ' + res.total + ' 条结果 · 按系统分组</div>' +
    res.groups.map(function (g) {
      return '<div class="result-group">' +
        '<div class="result-group-hd">' + icon(typeMeta(g.sys.type).icon) + esc(g.sys.name) + '<span>· ' + g.items.length + ' 条</span></div>' +
        g.items.map(function (it) {
          var sub = '';
          if (it.kind === 'account') {
            sub = '<span class="chip chip-env-' + envMeta(it.env.preset).cls + '">' + icon(envMeta(it.env.preset).icon) + esc(it.env.name) + '</span>' +
              '<span>' + highlight(it.note || '', qq) + '</span>';
          } else if (it.kind === 'env') {
            sub = '<span class="muted">环境</span><span>' + highlight(it.note || '无地址', qq) + '</span>';
          } else {
            sub = '<span class="muted">系统 · ' + it.sys.envs.length + ' 个环境 · ' + accountCount(it.sys) + ' 个账号</span>';
          }
          var ic = it.kind === 'account' ? 'key' : it.kind === 'env' ? 'folder' : typeMeta(it.sys.type).icon;
          return '<div class="result-item" role="button" tabindex="0" data-act="open-result" data-kind="' + it.kind + '" ' +
            'data-sys="' + it.sys.id + '" data-env="' + (it.env ? it.env.id : '') + '" data-acc="' + (it.acc ? it.acc.id : '') + '">' +
            '<span class="ti" style="width:26px;height:26px;border-radius:6px;background:var(--surface-3);display:flex;align-items:center;justify-content:center;color:var(--text-2)">' + icon(ic) + '</span>' +
            '<span class="ri-main"><span class="ri-title"><b>' + highlight(it.title, qq) + '</b>' +
              (it.kind === 'system' ? '<span class="chip">系统</span>' : '') + '</span>' +
              '<span class="ri-sub">' + sub + '</span></span>' +
            (it.kind === 'account' ?
              '<span class="ri-ops">' +
                '<button class="icon-btn" data-act="copy-user" data-id="' + it.acc.id + '" title="复制用户名" aria-label="复制用户名">' + icon('user') + '</button>' +
                '<button class="icon-btn" data-act="copy-pw" data-id="' + it.acc.id + '" title="复制密码" aria-label="复制密码">' + icon('copy') + '</button>' +
              '</span>' : '') +
          '</div>';
        }).join('') +
      '</div>';
    }).join('') +
    '<div class="kbd-tip"><span><kbd>↑</kbd><kbd>↓</kbd> 选择</span><span><kbd>Enter</kbd> 打开</span><span>复制操作不会离开当前页</span></div>' +
  '</div>';
}

function viewSearch(p) {
  var qq = p.get('q') || S.ui.searchQuery || '';
  var scope = p.get('scope') || S.ui.searchScope || 'all';
  S.ui.searchQuery = qq;
  S.ui.searchScope = scope;
  var scopes = [['all', '全部'], ['system', '系统'], ['env', '环境'], ['account', '账号']];
  var resultsHtml = searchResultsHtml(qq, scope);

  var body = pageShell(
    '<div class="page-hd">' +
      '<div class="ph-row">' +
        '<button class="icon-btn" data-act="go" data-route="/vault" aria-label="返回主工作区">' + icon('arrow-left') + '</button>' +
        '<h1>搜索</h1>' +
        '<div class="ph-actions"><button class="btn btn-sm" data-act="go" data-route="/vault">关闭</button></div>' +
      '</div>' +
      '<div class="bigsearch">' + icon('search') +
        '<input id="searchInput" placeholder="搜索系统、环境、账号、地址或备注" value="' + esc(qq) + '" aria-label="搜索关键词">' +
      '</div>' +
      '<div class="scope-row">' +
        '<span class="small muted" style="margin-right:2px">范围</span>' +
        scopes.map(function (s) {
          return '<button class="scope' + (scope === s[0] ? ' is-on' : '') + '" data-act="search-scope" data-scope="' + s[0] + '">' + s[1] + '</button>';
        }).join('') +
        '<span class="small muted" style="margin-left:auto">在已解锁的内容中检索 · 不搜索密码</span>' +
      '</div>' +
    '</div>' +
    '<div class="page-body" id="searchResults">' + resultsHtml + '</div>'
  );
  return appFrame(body);
}
