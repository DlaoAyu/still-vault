/* 静匣 StillVault · 应用外壳、路由与交互 */
'use strict';

/* ---------- 外壳 ---------- */
function titlebar(unlocked) {
  return '<header class="titlebar">' +
    '<div class="tb-brand"><span class="brandmark">' + icon('vault') + '</span><span class="tb-title">静匣 StillVault</span></div>' +
    '<span class="tb-sep"></span>' +
    '<div class="tb-vault">' +
      (unlocked
        ? '<span class="tb-vault-name">' + esc(S.db ? S.db.vault.name : '我的密码库') + '</span><span class="tb-dot"></span><span>已解锁</span>'
        : '<span class="tb-vault-name">本机密码库</span>') +
    '</div>' +
    '<div class="tb-right">' +
      '<span class="offline-badge" title="运行期无任何网络连接">' + icon('shield') + '完全离线</span>' +
      '<span class="clip-chip" id="clipChip"></span>' +
      (unlocked ? '<button class="tb-btn" data-act="lock" title="立即锁定并清空剪贴板（Ctrl+L）">' + icon('lock') + '锁定<span class="kbd">Ctrl+L</span></button>' : '') +
      '<div class="wctrl">' +
        '<button data-act="wctrl" aria-label="最小化" title="原型中窗口控制未启用">' + icon('minimize') + '</button>' +
        '<button data-act="wctrl" aria-label="最大化" title="原型中窗口控制未启用">' + icon('maximize') + '</button>' +
        '<button class="close" data-act="wctrl" aria-label="关闭" title="原型中窗口控制未启用">' + icon('x') + '</button>' +
      '</div>' +
    '</div>' +
  '</header>';
}
function appFrame(body) { return titlebar(true) + body; }
function pageShell(inner) { return '<div class="appbody"><div class="page">' + inner + '</div></div>'; }

/* ---------- 路由渲染 ---------- */
function render() {
  clearPageTimers();
  closeMenu();
  var p = S.route;
  var state = p.params.get('state') || '';

  /* 演示数据形态切换 */
  var mode = state === 'empty' ? 'empty' : state === 'systems' ? 'systems' : 'full';
  if (mode !== S.ui.dataMode) { initDB(mode); S.ui.dataMode = mode; }
  if (!S.db) { initDB('full'); S.ui.dataMode = 'full'; }

  document.body.classList.toggle('is-min', state === 'narrow');

  var html = '';
  var path = p.path;

  if (path === '/init') {
    html = viewInit(p.params);
  } else if (path === '/unlock') {
    html = viewUnlock(p.params);
  } else if (path === '/lock') {
    html = viewLock(p.params);
  } else if (path === '/recovery') {
    html = viewRecovery(p.params);
  } else if (path === '/vault') {
    html = viewVault(p.params);
  } else if (path === '/search') {
    html = viewSearch(p.params);
  } else if (path === '/settings') {
    html = viewSettings(p.params);
  } else if (path === '/backup') {
    html = viewBackup(p.params);
  } else if (path === '/import') {
    html = viewImport(p.params);
  } else if (path === '/password') {
    html = viewPassword(p.params);
  } else if (path === '/about') {
    html = viewAbout();
  } else if (path.indexOf('/system/') === 0 || path.indexOf('/env/') === 0 || path.indexOf('/account/') === 0) {
    if (path.indexOf('/account/') === 0 && p.params.get('gen')) {
      html = viewVault(new URLSearchParams('')) + accountDialog(p.params);
      setTimeout(openGenerator, 60);
    } else {
      html = viewVault(new URLSearchParams('')) +
        (path.indexOf('/system/') === 0 ? systemDialog(p.params) :
         path.indexOf('/env/') === 0 ? envDialog(p.params) : accountDialog(p.params));
    }
  } else {
    html = viewUnlock(new URLSearchParams(''));
  }

  if (path !== '/settings') S.ui.dirty = false;

  appEl.innerHTML = html;
  afterRender();
  buildReviewBar();
}

/* ---------- 渲染后处理 ---------- */
function afterRender() {
  updateClipChip();
  var p = S.route, state = p.params.get('state') || '';

  /* 删除确认输入：名称完全匹配后才允许提交 */
  var dangerInput = q('#dangerInput'), dangerOk = q('#dangerOk');
  if (dangerInput && dangerOk) {
    var expected = dangerInput.getAttribute('placeholder') || '';
    var checkName = function () { dangerOk.disabled = dangerInput.value.trim() !== expected; };
    dangerInput.addEventListener('input', checkName);
    dangerInput.addEventListener('keydown', function (e) {
      if (e.key === 'Enter' && !dangerOk.disabled) dangerOk.click();
    });
    checkName();
  }

  /* 路由式生成器：绑定参数控件 */
  if (q('#genPreview') && q('#genLen')) bindGenControls(document);

  /* 初始化：创建进度 */
  if (p.path === '/init' && p.params.get('step') === '4') {
    var bar = q('#initBar'), pct = q('#initPct');
    if (bar && pct) {
      var steps = [[25, 300], [55, 800], [82, 1400], [100, 1950]];
      steps.forEach(function (s) {
        later(function () {
          if (!q('#initBar')) return;
          bar.style.width = s[0] + '%';
          pct.textContent = s[0] + '%';
          if (s[0] === 55) { var e2 = q('#initStep2'); if (e2) e2.classList.add('is-ok'), e2.innerHTML = icon('check-circle') + '加密库文件已写入'; }
          if (s[0] === 82) { var e3 = q('#initStep3'); if (e3) e3.classList.add('is-ok'), e3.innerHTML = icon('check-circle') + '首份滚动备份已生成'; }
        }, s[1]);
      });
      later(function () {
        navigate('/vault');
        toast('密码库已创建，已进入主工作区', 'success', 'check-circle');
      }, 2500);
    }
  }

  /* 初始化：风险确认 */
  if (p.path === '/init' && p.params.get('step') === '3') {
    var ack = q('#riskAck');
    if (ack) ack.addEventListener('change', function () {
      var err = q('#riskErr');
      if (err) err.classList.toggle('is-on', !ack.checked);
    });
  }

  /* 初始化：密码强度实时反馈 */
  if (p.path === '/init' && p.params.get('step') === '2') {
    var np = q('#newPw');
    if (np) np.addEventListener('input', function () { updateInitStrength(np.value); });
    var np2 = q('#newPw2');
    if (np2) np2.addEventListener('input', function () {
      var err = q('#pwMatchErr');
      if (err) err.classList.toggle('is-on', np2.value !== np.value && np2.value.length > 0);
    });
    if (np) updateInitStrength(np.value);
  }

  /* 解锁页：节流倒计时 */
  if (p.path === '/unlock' && state === 'throttle') {
    var left = 27;
    var el = q('#throttleLeft');
    var tick = setInterval(function () {
      left -= 1;
      if (!q('#throttleLeft')) { clearInterval(tick); return; }
      el.textContent = '00:' + pad2(Math.max(left, 0));
      if (left <= 0) {
        clearInterval(tick);
        var btn = q('[data-act="unlock"]');
        var input = q('#unlockPw');
        if (btn) { btn.disabled = false; btn.textContent = '解锁'; }
        if (input) input.disabled = false;
      }
    }, 1000);
    S.ui.timers.push(tick);
  }

  /* 主工作区：搜索框跳转 */
  if (p.path === '/vault') {
    var vs = q('#vaultSearch');
    if (vs) {
      vs.addEventListener('mousedown', function (e) { e.preventDefault(); navigate('/search'); });
      vs.addEventListener('keydown', function (e) {
        if (e.key.length === 1) { navigate('/search?q=' + encodeURIComponent(e.key)); }
      });
    }
  }

  /* 搜索页：聚焦与实时检索 */
  if (p.path === '/search') {
    var si = q('#searchInput');
    if (si) {
      si.focus();
      var v = si.value;
      si.setSelectionRange(v.length, v.length);
      si.addEventListener('input', function () {
        S.ui.searchQuery = si.value;
        S.ui.searchIndex = -1;
        var res = q('#searchResults');
        if (res) res.innerHTML = searchResultsHtml(si.value, S.ui.searchScope);
        history.replaceState(null, '', '#/search' + (si.value ? '?q=' + encodeURIComponent(si.value) + (S.ui.searchScope !== 'all' ? '&scope=' + S.ui.searchScope : '') : ''));
      });
    }
  }

  /* 备份：导出进度 */
  if (p.path === '/backup' && state === 'exporting') {
    animateProgress('exportBar', 'exportPct', 1500, function () {
      navigate('/backup?state=exported');
      toast('加密备份已导出', 'success', 'download');
    });
  }

  /* 备份：恢复进度 */
  if (p.path === '/backup' && state === 'restoring') {
    animateProgress('restoreBar', 'restorePct', 2400, function () {
      navigate('/backup?tab=restore&state=restored');
      toast('恢复完成', 'success', 'check-circle');
    });
  }

  /* 异常页：从备份恢复 */
  if (p.path === '/recovery' && state === 'restoring') {
    animateProgress('recBar', 'recPct', 2200, function () {
      navigate('/unlock');
      toast('已从备份恢复，请使用该备份对应的主密码解锁', 'success', 'check-circle');
    });
  }

  /* 修改主密码：重加密进度 */
  if (p.path === '/password' && state === 'progress') {
    animateProgress('rekeyBar', 'rekeyPct', 2800, function () {
      navigate('/settings?tab=security');
      toast('主密码已更新，旧主密码已失效', 'success', 'check-circle');
    });
  }

  /* 导入：自动进入完成页 */
  if (p.path === '/import' && p.params.get('step') === '5') {
    later(function () { navigate('/import?step=6'); }, 2200);
  }

  /* 记录表单初始值，用于“未保存离开”确认 */
  if (q('#scrim')) {
    S.ui.formInit = formSnapshot();
  } else {
    S.ui.formInit = null;
  }
}

function animateProgress(barId, pctId, duration, done) {
  var bar = q('#' + barId), pct = q('#' + pctId);
  if (!bar || !pct) return;
  var start = Date.now();
  var timer = setInterval(function () {
    if (!q('#' + barId)) { clearInterval(timer); return; }
    var t = Math.min(1, (Date.now() - start) / duration);
    var v = Math.round(4 + t * 96);
    bar.style.width = v + '%';
    pct.textContent = v + '%';
    if (t >= 1) { clearInterval(timer); if (done) done(); }
  }, 90);
  S.ui.timers.push(timer);
}

function updateInitStrength(pw) {
  var wrap = q('#strengthWrap');
  if (wrap) wrap.innerHTML = strengthMeter(pw, 'initStrength');
  var np = q('#newPw');
  if (np && pw.length >= 12) {
    np.classList.remove('is-error');
    var lenErr = q('#pwLenErr');
    if (lenErr) lenErr.classList.remove('is-on');
  }
  var rules = qa('.pw-rule');
  if (rules.length >= 3) {
    rules[0].classList.toggle('is-ok', pw.length >= 12);
    rules[0].innerHTML = icon(pw.length >= 12 ? 'check-circle' : 'info') + '至少 12 个字符';
    rules[1].classList.toggle('is-ok', /[a-z]/.test(pw) && /[A-Z]/.test(pw));
    rules[1].innerHTML = icon(/[a-z]/.test(pw) && /[A-Z]/.test(pw) ? 'check-circle' : 'info') + '同时包含大小写字母';
    rules[2].classList.toggle('is-ok', /[\d\W]/.test(pw));
    rules[2].innerHTML = icon(/[\d\W]/.test(pw) ? 'check-circle' : 'info') + '包含数字或符号';
  }
}

/* ---------- 菜单 ---------- */
function closeMenu() {
  var m = q('#ctxMenu');
  if (m) m.remove();
}
function openMenu(anchor, items) {
  closeMenu();
  var rect = anchor.getBoundingClientRect();
  var menu = document.createElement('div');
  menu.className = 'menu';
  menu.id = 'ctxMenu';
  menu.setAttribute('role', 'menu');
  menu.innerHTML = items.map(function (it) {
    if (it.sep) return '<hr>';
    return '<button role="menuitem" class="' + (it.danger ? 'danger' : '') + '" data-act="' + it.act + '"' +
      (it.env ? ' data-env="' + it.env + '"' : '') + '>' + icon(it.icon || 'chevron-right') + it.label +
      (it.kbd ? '<span class="menu-kbd">' + it.kbd + '</span>' : '') + '</button>';
  }).join('');
  menu.style.position = 'fixed';
  var left = Math.min(rect.left, window.innerWidth - 220);
  var top = Math.min(rect.bottom + 4, window.innerHeight - items.length * 32 - 24);
  menu.style.left = Math.max(8, left) + 'px';
  menu.style.top = Math.max(8, top) + 'px';
  document.body.appendChild(menu);
  var first = menu.querySelector('button');
  if (first) first.focus();
  setTimeout(function () {
    document.addEventListener('mousedown', onMenuOutside);
  }, 0);
}
function onMenuOutside(e) {
  var menu = q('#ctxMenu');
  if (menu && !menu.contains(e.target)) { closeMenu(); document.removeEventListener('mousedown', onMenuOutside); }
}

/* ---------- 操作 ---------- */
function formSnapshot() {
  var s = q('#scrim');
  if (!s) return null;
  return qa('input,textarea,select', s).map(function (e) {
    return (e.type === 'checkbox' || e.type === 'radio') ? String(e.checked) : e.value;
  }).join('\u0001');
}
function requestCloseModal() {
  var now = formSnapshot();
  if (S.ui.formInit !== null && now !== null && now !== S.ui.formInit) {
    confirmDanger({
      title: '放弃未保存的更改？',
      headline: '表单内容尚未保存',
      bullets: [
        '关闭后本次输入的内容会丢失；',
        '已经保存的系统、环境与账号不受影响。'
      ],
      confirmText: '放弃更改',
      note: '按 Esc 或点击「取消」也会出现此确认。',
      onConfirm: function () { S.ui.formInit = null; navigate('/vault'); }
    });
    return;
  }
  S.ui.formInit = null;
  navigate('/vault');
}

function handleAction(act, el, ev) {
  var ctx = selectedContext();
  switch (act) {
    case 'go': navigate(el.dataset.route); break;
    case 'wctrl': toast('这里是网页原型，窗口控制未启用；产品中由 Windows 标题栏承载。', 'neutral', 'info'); break;
    case 'quit-app': toast('原型中不退出应用；产品中会关闭窗口并释放库写入锁。', 'neutral', 'info'); break;
    case 'close-dialog': closeDialog(); break;
    case 'close-modal': requestCloseModal(); break;

    case 'lock': lockNow('manual'); break;
    case 'unlock': doUnlock(el); break;
    case 'forgot':
      openDialog({
        title: '忘记主密码怎么办？',
        cls: 'is-narrow',
        body: '<div class="notice notice-danger">' + icon('alert') +
          '<div><b>没有找回办法。</b>主密码不被保存，也不存在任何后门、恢复密钥或客服流程。若确实忘记，只能从之前的加密备份恢复，或重新建立一个空库。</div></div>' +
          '<p class="small muted" style="margin-top:10px;line-height:1.7">如果你还记得大致内容，可以在本机慢慢尝试；连续错误会进入递增等待，等待状态重启后仍然有效。</p>',
        footer: '<button class="btn" data-act="close-dialog">知道了</button>' +
          '<button class="btn" data-act="go" data-route="/recovery">查看恢复选项</button>'
      });
      break;

    case 'init-next': {
      var next = el.dataset.step;
      if (next === '3') {
        var np = q('#newPw'), np2 = q('#newPw2');
        if (!np || np.value.length < 12) {
          var e1 = q('#pwLenErr');
          if (e1) e1.classList.add('is-on');
          if (np) { np.classList.add('is-error'); np.focus(); }
          return;
        }
        if (np2.value !== np.value) {
          var e2 = q('#pwMatchErr');
          if (e2) e2.classList.add('is-on');
          np2.classList.add('is-error'); np2.focus();
          return;
        }
      }
      navigate('/init?step=' + next);
      break;
    }
    case 'init-create': {
      var ack = q('#riskAck');
      if (!ack || !ack.checked) {
        var err = q('#riskErr');
        if (err) err.classList.add('is-on');
        toast('请先勾选风险确认项', 'danger', 'alert');
        return;
      }
      navigate('/init?step=4&state=creating');
      break;
    }

    case 'select-system': {
      S.ui.sysId = el.dataset.id;
      var sys = findSystem(S.ui.sysId);
      S.ui.envId = sys && sys.envs[0] ? sys.envs[0].id : null;
      S.ui.accId = sys && sys.envs[0] && sys.envs[0].accounts[0] ? sys.envs[0].accounts[0].id : null;
      hidePassword();
      render();
      break;
    }
    case 'select-account': {
      S.ui.accId = el.dataset.id;
      if (el.dataset.env) S.ui.envId = el.dataset.env;
      hidePassword();
      render();
      break;
    }
    case 'select-env': {
      S.ui.envId = el.dataset.id;
      var e = findEnv(ctx.sys, S.ui.envId);
      S.ui.accId = e && e.accounts[0] ? e.accounts[0].id : null;
      hidePassword();
      render();
      break;
    }
    case 'sort-systems':
      S.db.systems.sort(function (a, b) { return a.name.localeCompare(b.name, 'zh-CN'); });
      render();
      toast('已按名称排序', 'neutral', 'sort');
      break;
    case 'clear-filter':
      S.ui.filterType = '全部类型';
      render();
      break;

    case 'open-new-system': navigate('/system/new'); break;
    case 'open-edit-system': navigate('/system/edit'); break;
    case 'open-new-env': navigate('/env/new'); break;
    case 'open-edit-env': navigate('/env/edit'); break;
    case 'open-new-account':
      if (el.dataset.env) S.ui.envId = el.dataset.env;
      navigate('/account/new');
      break;
    case 'open-edit-account': navigate('/account/edit'); break;

    case 'system-menu':
      openMenu(el, [
        { label: '新建环境', icon: 'plus', act: 'open-new-env' },
        { label: '编辑系统', icon: 'edit', act: 'open-edit-system' },
        { sep: true },
        { label: '删除系统…', icon: 'trash', act: 'to-delete-system', danger: true }
      ]);
      break;
    case 'env-menu':
      if (el.dataset.id) S.ui.envId = el.dataset.id;
      openMenu(el, [
        { label: '在此环境新建账号', icon: 'plus', act: 'open-new-account' },
        { label: '编辑环境', icon: 'edit', act: 'open-edit-env' },
        { sep: true },
        { label: '删除环境…', icon: 'trash', act: 'to-delete-env', danger: true }
      ]);
      break;
    case 'acc-menu':
      if (el.dataset.id) S.ui.accId = el.dataset.id;
      openMenu(el, [
        { label: '复制用户名', icon: 'user', act: 'copy-user', kbd: 'Ctrl+Shift+C' },
        { label: '复制密码', icon: 'copy', act: 'copy-pw', kbd: 'Ctrl+C' },
        { sep: true },
        { label: '编辑账号', icon: 'edit', act: 'open-edit-account' },
        { label: '删除账号…', icon: 'trash', act: 'to-delete-account', danger: true }
      ]);
      break;
    case 'to-delete-system': navigate('/system/delete'); break;
    case 'to-delete-env': navigate('/env/delete'); break;
    case 'to-delete-account': navigate('/account/delete'); break;

    case 'copy-pw': {
      var acc = el.dataset.id ? (locate(el.dataset.id) || {}).acc : ctx.acc;
      if (acc) copyValue(acc.password, '密码');
      break;
    }
    case 'copy-user': {
      var au = el.dataset.id ? (locate(el.dataset.id) || {}).acc : ctx.acc;
      if (au) copyValue(au.username, '用户名');
      break;
    }
    case 'toggle-pw': {
      if (S.ui.revealed === ctx.acc.id) {
        hidePassword();
      } else {
        revealPassword(ctx.acc.id);
      }
      render();
      break;
    }
    case 'toggle-input-pw': {
      var input = q('#' + el.dataset.target);
      if (!input) break;
      var show = input.type === 'password';
      input.type = show ? 'text' : 'password';
      el.innerHTML = icon(show ? 'eye-off' : 'eye');
      el.setAttribute('aria-label', show ? '隐藏密码' : '显示密码');
      input.focus();
      break;
    }

    case 'save-system': saveSystem(el.dataset.mode); break;
    case 'save-env': saveEnv(el.dataset.mode); break;
    case 'save-account': saveAccount(el.dataset.mode); break;
    case 'delete-system': deleteSystem(); break;
    case 'delete-env': deleteEnv(); break;
    case 'delete-account': deleteAccount(); break;

    case 'open-generator':
      S.ui.gen.value = genPassword(S.ui.gen);
      navigate('/vault?gen=1');
      break;
    case 'open-gen-in-form':
      S.ui.gen.value = genPassword(S.ui.gen);
      openGenerator();
      break;
    case 'gen-regenerate': regenerateGen(); break;
    case 'gen-copy':
      copyValue(S.ui.gen.value, '生成的密码');
      break;
    case 'gen-use': {
      var target = q('#accPw');
      if (target) {
        target.value = S.ui.gen.value;
        target.type = 'password';
        closeGen();
        toast('已将生成的密码填入表单，保存后才会写入库', 'success', 'key');
      } else {
        regenerateGen();
      }
      break;
    }
    case 'close-gen': closeGen(); break;

    case 'settings-tab': navigate('/settings?tab=' + el.dataset.tab); break;
    case 'settings-save':
      S.ui.dirty = false;
      S.ui.settingsBefore = null;
      toast('设置已保存并立即生效', 'success', 'check-circle');
      render();
      break;
    case 'settings-discard':
      if (S.ui.settingsBefore) S.settings = clone(S.ui.settingsBefore);
      S.ui.dirty = false;
      render();
      toast('已放弃未保存的更改', 'neutral', 'info');
      break;

    case 'backup-tab': navigate('/backup?tab=' + el.dataset.tab); break;
    case 'export-start': navigate('/backup?state=exporting'); break;
    case 'pick-export-path': toast('原型中不打开文件对话框；产品中会调用 Windows 保存对话框。', 'neutral', 'folder'); break;
    case 'pick-restore':
      S.ui.restoreFile = true;
      render();
      break;
    case 'restore-cancel':
      S.ui.restoreFile = false;
      render();
      break;
    case 'restore-start': {
      var modeEl = q('input[name="restoreMode"]:checked');
      if (modeEl && modeEl.value === 'replace') {
        confirmDanger({
          title: '覆盖当前密码库？',
          headline: '将用备份内容替换当前库',
          bullets: [
            '当前库中不在该备份里的系统、环境与账号会被删除；',
            '恢复前会自动把当前库另存为快照备份；',
            '恢复期间库处于独占状态，其他实例无法访问。'
          ],
          confirmText: '覆盖并恢复',
          note: '若不确定备份内容，请先返回并导出当前库作为额外备份。',
          onConfirm: function () { navigate('/backup?tab=restore&state=restoring'); }
        });
      } else {
        navigate('/backup?tab=restore&state=restoring');
      }
      break;
    }

    case 'import-next': {
      var s = el.dataset.step;
      if (s === '5') { navigate('/import?step=5'); break; }
      navigate('/import?step=' + s);
      break;
    }
    case 'import-pick': toast('原型中不打开文件对话框；产品中会调用 Windows 打开对话框。', 'neutral', 'file'); break;
    case 'import-template': toast('模板 CSV 已在原型中准备好（演示）', 'neutral', 'download'); break;
    case 'import-export-errors': toast('错误行 CSV 已生成（演示）', 'neutral', 'download'); break;

    case 'search-scope':
      navigate('/search?q=' + encodeURIComponent(S.ui.searchQuery) + '&scope=' + el.dataset.scope);
      break;
    case 'open-result': {
      S.ui.sysId = el.dataset.sys;
      S.ui.envId = el.dataset.env || null;
      S.ui.accId = el.dataset.acc || null;
      hidePassword();
      navigate('/vault');
      break;
    }
    case 'search-clear':
      S.ui.searchQuery = '';
      navigate('/search');
      break;

    case 'rekey-start': rekeyStart(); break;
    case 'restore-backup': navigate('/recovery?state=restoring'); break;
    case 'diagnostics':
      toast('诊断信息已导出（不含凭据与主密码）', 'success', 'download');
      break;
    case 'copy-hash':
      copyValue('9f2c1a7b4e8d0c53a6b1f9e2d7c4a80b3e6f1d9c2b5a7e4f0d8c6b3a1e9f7d5c', '校验和');
      break;

    case 'pick-path':
    case 'pick-vault':
      toast('原型中不打开文件对话框；产品中会调用 Windows 文件选择框。', 'neutral', 'folder');
      break;
  }
}

/* ---------- 表单保存 ---------- */
function showFieldError(input, msg) {
  if (!input) return;
  input.classList.add('is-error');
  input.focus();
  if (msg) toast(msg, 'danger', 'alert');
}
function saveSystem(mode) {
  var nameEl = q('#sysName');
  var name = nameEl ? nameEl.value.trim() : '';
  if (!name) { showFieldError(nameEl, '系统名称不能为空'); return; }
  var type = q('#sysType').value;
  var notes = q('#sysNotes').value;
  if (mode === 'edit') {
    var sys = selectedContext().sys;
    sys.name = name; sys.type = type; sys.notes = notes; sys.updated = currentTime();
    toast('系统已保存', 'success', 'check-circle');
  } else {
    var ns = { id: 'sys-' + Date.now(), name: name, type: type, notes: notes, envs: [], updated: currentTime() };
    S.db.systems.push(ns);
    S.ui.sysId = ns.id; S.ui.envId = null; S.ui.accId = null;
    if (S.ui.dataMode === 'empty') S.ui.dataMode = 'full';
    toast('系统已创建，接下来为它添加环境', 'success', 'check-circle');
  }
  hidePassword();
  navigate('/vault');
}
function saveEnv(mode) {
  var nameEl = q('#envName');
  var name = nameEl ? nameEl.value.trim() : '';
  var sys = selectedContext().sys;
  if (!sys) { navigate('/vault'); return; }
  if (!name) { showFieldError(nameEl, '环境名称不能为空'); return; }
  var dup = (sys.envs || []).filter(function (e) {
    return e.name.toLowerCase() === name.toLowerCase() && (!(mode === 'edit') || e.id !== S.ui.envId);
  });
  if (dup.length) {
    nameEl.classList.add('is-error');
    var err = q('#envNameErr');
    if (err) { err.classList.add('is-on'); }
    nameEl.focus();
    return;
  }
  var presetEl = q('input[name="envPreset"]:checked');
  var preset = presetEl ? presetEl.value : '自定义';
  var host = q('#envHost').value.trim();
  var notes = q('#envNotes').value;
  if (mode === 'edit') {
    var env = selectedContext().env;
    env.name = name; env.preset = preset; env.host = host; env.notes = notes;
    toast('环境已保存', 'success', 'check-circle');
  } else {
    var ne = { id: 'env-' + Date.now(), name: name, preset: preset, host: host, notes: notes, accounts: [] };
    sys.envs.push(ne);
    S.ui.envId = ne.id; S.ui.accId = null;
    toast('环境已创建，现在可以添加账号', 'success', 'check-circle');
  }
  navigate('/vault');
}
function saveAccount(mode) {
  var userEl = q('#accUser'), pwEl = q('#accPw'), urlEl = q('#accUrl'), portEl = q('#accPort');
  var user = userEl.value.trim(), pw = pwEl.value, url = urlEl.value.trim(), port = portEl.value.trim();
  if (!user) { showFieldError(userEl, '用户名不能为空'); return; }
  if (!pw) { showFieldError(pwEl, '密码不能为空'); return; }
  if (url.length > 500) { showFieldError(urlEl, '地址不能超过 500 个字符'); return; }
  if (port && (!/^\d+$/.test(port) || Number(port) < 1 || Number(port) > 65535)) {
    showFieldError(portEl, '端口必须是 1–65535 之间的整数'); return;
  }
  var notes = q('#accNotes').value;
  var env = selectedContext().env;
  if (!env) { toast('请先选择一个环境', 'danger', 'alert'); return; }
  var now = currentTime().slice(0, 10);
  if (mode === 'edit') {
    var acc = selectedContext().acc;
    if (acc.password !== pw) acc.updated = now;
    acc.username = user; acc.password = pw; acc.url = url; acc.port = port; acc.notes = notes;
    toast('账号已保存并加密落库', 'success', 'check-circle');
  } else {
    var na = { id: 'acc-' + Date.now(), username: user, role: '', password: pw, url: url, port: port, notes: notes, updated: now };
    env.accounts.push(na);
    S.ui.accId = na.id;
    toast('账号已创建并加密落库', 'success', 'check-circle');
  }
  hidePassword();
  navigate('/vault');
}
function deleteSystem() {
  var sys = selectedContext().sys;
  if (!sys) return;
  var input = q('#dangerInput');
  if (input && input.value.trim() !== sys.name) {
    input.classList.add('is-error');
    input.focus();
    toast('名称不匹配，未执行删除', 'danger', 'alert');
    return;
  }
  S.db.systems = S.db.systems.filter(function (s) { return s.id !== sys.id; });
  S.ui.sysId = S.db.systems[0] ? S.db.systems[0].id : null;
  S.ui.envId = S.db.systems[0] && S.db.systems[0].envs[0] ? S.db.systems[0].envs[0].id : null;
  S.ui.accId = null;
  hidePassword();
  navigate('/vault');
  toast('已删除「' + esc(sys.name) + '」，并生成快照备份', 'success', 'trash');
}
function deleteEnv() {
  var sys = selectedContext().sys, env = selectedContext().env;
  if (!sys || !env) return;
  sys.envs = sys.envs.filter(function (e) { return e.id !== env.id; });
  S.ui.envId = sys.envs[0] ? sys.envs[0].id : null;
  S.ui.accId = null;
  navigate('/vault');
  toast('已删除环境「' + esc(env.name) + '」，并生成快照备份', 'success', 'trash');
}
function deleteAccount() {
  var env = selectedContext().env, acc = selectedContext().acc;
  if (!env || !acc) return;
  env.accounts = env.accounts.filter(function (a) { return a.id !== acc.id; });
  S.ui.accId = env.accounts[0] ? env.accounts[0].id : null;
  hidePassword();
  navigate('/vault');
  toast('已删除账号「' + esc(acc.username) + '」，并生成快照备份', 'success', 'trash');
}

/* ---------- 生成器 ---------- */
function regenerateGen() {
  S.ui.gen.value = genPassword(S.ui.gen);
  var prev = q('#genPreview');
  if (prev) {
    prev.textContent = S.ui.gen.value;
    var st = strengthOf(S.ui.gen.value);
    var meter = prev.parentElement.querySelector('.meter');
    if (meter) {
      meter.className = 'meter ' + st.cls;
      meter.innerHTML = Array.apply(null, Array(4)).map(function (_, i) { return '<i class="' + (i < st.score ? 'on' : '') + '"></i>'; }).join('');
    }
    var label = prev.parentElement.querySelector('.strength b');
    if (label) label.textContent = st.label;
    var len = prev.parentElement.querySelector('.strength .muted');
    if (len) len.textContent = S.ui.gen.value.length + ' 个字符';
  }
}
function closeGen() {
  var g = q('#genScrim');
  if (g) { g.remove(); return; }
  navigate('/vault');
}
function openGenerator() {
  var wrap = document.createElement('div');
  wrap.innerHTML = generatorDialogHtml(true);
  var node = wrap.firstElementChild;
  appEl.appendChild(node);
  bindGenControls(node);
  var first = node.querySelector('.gen-preview');
  if (first) first.focus();
}
function bindGenControls(root) {
  var len = q('#genLen', root), num = q('#genLenNum', root);
  if (len) {
    len.addEventListener('input', function () {
      S.ui.gen.len = Number(len.value);
      num.textContent = len.value;
      regenerateGen();
    });
  }
  ['genUpper:upper', 'genLower:lower', 'genDigits:digits', 'genSymbols:symbols', 'genExclude:exclude'].forEach(function (pair) {
    var parts = pair.split(':');
    var box = q('#' + parts[0], root);
    if (box) box.addEventListener('change', function () {
      S.ui.gen[parts[1]] = box.checked;
      regenerateGen();
    });
  });
}

/* ---------- 主密码 / 解锁 / 锁定 ---------- */
function doUnlock(btn) {
  if (btn.disabled) return;
  btn.disabled = true;
  btn.innerHTML = '<span class="spinner is-light"></span>正在解锁…';
  var pw = q('#unlockPw');
  later(function () {
    navigate('/vault');
    toast('已解锁。空闲 ' + S.settings.autoLock + ' 分钟后自动锁定', 'success', 'unlock');
  }, 700);
}
function lockNow(reason) {
  hidePassword();
  if (S.clip.timer) { clearInterval(S.clip.timer); S.clip.timer = null; }
  if (S.clip.on) {
    S.clip.on = false;
    try { if (navigator.clipboard && window.isSecureContext) navigator.clipboard.writeText(''); } catch (e) {}
  }
  closeDialog(true);
  closeMenu();
  S.ui.dirty = false;
  navigate('/lock?reason=' + (reason || 'manual'));
}
function rekeyStart() {
  var oldEl = q('#oldPw'), newEl = q('#newPw'), n2 = q('#newPw2');
  var ok = true;
  if (!oldEl.value) { oldEl.classList.add('is-error'); ok = false; }
  if (!newEl.value || newEl.value.length < 12) {
    newEl.classList.add('is-error');
    var err = newEl.closest('.field').querySelector('.field-error');
    if (err) err.classList.add('is-on');
    ok = false;
  }
  if (n2.value !== newEl.value) {
    n2.classList.add('is-error'); ok = false;
    toast('两次输入的新主密码不一致', 'danger', 'alert');
  }
  if (!ok) return;
  navigate('/password?state=progress');
}

/* ---------- 自动锁定 ---------- */
var lastActivity = Date.now();
['mousemove', 'mousedown', 'keydown', 'wheel', 'touchstart'].forEach(function (ev) {
  document.addEventListener(ev, function () { lastActivity = Date.now(); }, { passive: true });
});

/* 窗口失焦立即重新遮罩密码（不隐藏窗口内容） */
window.addEventListener('blur', function () {
  if (!S.ui.revealed) return;
  hidePassword();
  if (!q('#dlgScrim') && !q('#scrim') && !q('#genScrim')) render();
});
setInterval(function () {
  if (!S.db) return;
  var unlocked = ['/vault', '/search', '/settings', '/backup', '/import', '/about', '/password', '/system', '/env', '/account']
    .some(function (p) { return S.route.path.indexOf(p) === 0; });
  if (!unlocked) return;
  var idle = Date.now() - lastActivity;
  if (idle >= (S.settings.autoLock || 5) * 60000) {
    lockNow('idle');
    lastActivity = Date.now();
  }
}, 5000);

/* ---------- 快捷键 ---------- */
document.addEventListener('keydown', function (e) {
  var inField = /INPUT|TEXTAREA|SELECT/.test(document.activeElement.tagName);

  if (e.code === 'Backquote') {
    var rb = q('#reviewbar');
    if (rb) {
      S.ui.rbOpen = !S.ui.rbOpen;
      rb.classList.toggle('is-collapsed', !S.ui.rbOpen);
      rb.classList.remove('is-hidden');
    }
    return;
  }
  if (e.key === 'Escape') {
    var menu = q('#ctxMenu');
    if (menu) { closeMenu(); return; }
    var gen = q('#genScrim');
    if (gen) { gen.remove(); return; }
    var dlg = q('#dlgScrim');
    if (dlg) { closeDialog(); return; }
    if (q('#scrim') && /^\/(system|env|account)\//.test(S.route.path)) { requestCloseModal(); return; }
    if (S.route.path === '/search') { navigate('/vault'); return; }
  }
  if (e.ctrlKey && !e.altKey && !e.metaKey) {
    var k = e.key.toLowerCase();
    if (k === 'l') { e.preventDefault(); lockNow('manual'); return; }
    if (k === 'f') {
      e.preventDefault();
      if (S.route.path !== '/search') navigate('/search');
      return;
    }
    if (k === 'n') { e.preventDefault(); navigate('/system/new'); return; }
    if (k === 'g') {
      var gp = q('#genPreview');
      if (gp) { e.preventDefault(); regenerateGen(); }
      return;
    }
    if (k === 's' && S.route.path === '/settings') {
      e.preventDefault();
      var save = q('[data-act="settings-save"]');
      if (save) save.click();
      return;
    }
    if (k === 'c' && e.shiftKey === false && S.route.path === '/vault' && !inField) {
      e.preventDefault();
      if (selectedContext().acc) copyValue(selectedContext().acc.password, '密码');
      return;
    }
    if (k === 'c' && e.shiftKey && S.route.path === '/vault' && !inField) {
      e.preventDefault();
      if (selectedContext().acc) copyValue(selectedContext().acc.username, '用户名');
      return;
    }
  }
  /* 搜索页方向键 */
  if (S.route.path === '/search') {
    var items = qa('.result-item');
    if (!items.length) return;
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      var idx = S.ui.searchIndex;
      idx = e.key === 'ArrowDown' ? Math.min(items.length - 1, idx + 1) : Math.max(0, idx - 1);
      S.ui.searchIndex = idx;
      items.forEach(function (it, i) { it.classList.toggle('is-active', i === idx); });
      items[idx].scrollIntoView({ block: 'nearest' });
    } else if (e.key === 'Enter') {
      var active = items[S.ui.searchIndex >= 0 ? S.ui.searchIndex : 0];
      if (active && document.activeElement === q('#searchInput')) {
        e.preventDefault();
        active.click();
      }
    }
  }
  /* 列表行键盘激活 */
  if (e.key === 'Enter' && document.activeElement && document.activeElement.dataset && document.activeElement.dataset.act) {
    var row = document.activeElement;
    if (row.classList.contains('sys-row') || row.classList.contains('acct-row') || row.classList.contains('result-item')) {
      e.preventDefault();
      row.click();
    }
  }
});

/* ---------- 事件绑定 ---------- */
document.addEventListener('click', function (e) {
  var t = e.target.closest('[data-act]');
  if (!t) return;
  /* 行内按钮优先，阻止父级行也响应 */
  e.stopPropagation();
  handleAction(t.dataset.act, t, e);
});

document.addEventListener('contextmenu', function (e) {
  var row = e.target.closest('[data-ctx]');
  if (!row) return;
  e.preventDefault();
  var kind = row.dataset.ctx;
  if (kind === 'system') {
    S.ui.sysId = row.dataset.id;
    var sys = findSystem(S.ui.sysId);
    S.ui.envId = sys && sys.envs[0] ? sys.envs[0].id : null;
    S.ui.accId = sys && sys.envs[0] && sys.envs[0].accounts[0] ? sys.envs[0].accounts[0].id : null;
    render();
    var nr = q('.sys-row.is-active');
    if (nr) openMenu(nr, [
      { label: '新建环境', icon: 'plus', act: 'open-new-env' },
      { label: '编辑系统', icon: 'edit', act: 'open-edit-system' },
      { sep: true },
      { label: '删除系统…', icon: 'trash', act: 'to-delete-system', danger: true }
    ]);
  } else if (kind === 'env') {
    S.ui.envId = row.dataset.id;
    openMenu(row, [
      { label: '在此环境新建账号', icon: 'plus', act: 'open-new-account' },
      { label: '编辑环境', icon: 'edit', act: 'open-edit-env' },
      { sep: true },
      { label: '删除环境…', icon: 'trash', act: 'to-delete-env', danger: true }
    ]);
  } else if (kind === 'account') {
    S.ui.accId = row.dataset.id;
    if (row.dataset.env) S.ui.envId = row.dataset.env;
    render();
    var ar = q('.acct-row.is-active');
    if (ar) openMenu(ar, [
      { label: '复制用户名', icon: 'user', act: 'copy-user' },
      { label: '复制密码', icon: 'copy', act: 'copy-pw' },
      { sep: true },
      { label: '编辑账号', icon: 'edit', act: 'open-edit-account' },
      { label: '删除账号…', icon: 'trash', act: 'to-delete-account', danger: true }
    ]);
  }
});

/* 密码输入框：失去焦点立即恢复遮罩（点击眼睛本身除外） */
document.addEventListener('focusout', function (e) {
  if (!e.target || e.target.type !== 'text') return;
  var affix = e.target.closest ? e.target.closest('.input-affix') : null;
  if (!affix) return;
  var eye = affix.querySelector('[data-act="toggle-input-pw"]');
  if (e.relatedTarget === eye) return;
  e.target.type = 'password';
  if (eye) {
    eye.innerHTML = icon('eye');
    eye.setAttribute('aria-label', '显示密码');
  }
});

/* 设置项变更（即时生效 + 标记未保存） */
document.addEventListener('change', function (e) {
  var card = e.target.closest ? e.target.closest('.radio-card') : null;
  if (card && card.parentElement) {
    qa('.radio-card', card.parentElement).forEach(function (c) { c.classList.toggle('is-on', c === card); });
  }
  if (S.route.path === '/vault' && e.target.id === 'typeFilter') {
    S.ui.filterType = e.target.value;
    ensureSelection();
    render();
    return;
  }
  var id = e.target.id;
  if (!id || S.route.path !== '/settings') return;
  if (!S.ui.settingsBefore) S.ui.settingsBefore = clone(S.settings);

  if (id === 'setAutoLock') {
    S.settings.autoLock = Number(e.target.value);
    S.ui.dirty = true;
    toast('空闲自动锁定已设为 ' + e.target.value + ' 分钟', 'neutral', 'clock');
  } else if (id === 'setMinLock') {
    S.settings.lockOnMinimize = e.target.checked;
    S.ui.dirty = true;
  } else if (id === 'setBackupOnSave') {
    S.settings.backupOnSave = e.target.checked;
    S.ui.dirty = true;
  } else if (id === 'setKeep') {
    S.settings.backupKeep = parseInt(e.target.value, 10);
    S.ui.dirty = true;
  } else if (id === 'setClip') {
    var val = Number(e.target.value);
    if (val === 0) {
      confirmDanger({
        title: '关闭剪贴板自动清除？',
        headline: '密码会一直留在剪贴板里',
        bullets: [
          '其他程序可以随时读取剪贴板内容；',
          '使用系统剪贴板历史或云剪贴板时，密码可能被同步到其他设备；',
          '锁定静匣时会清空剪贴板，但在此之前风险持续存在。'
        ],
        confirmText: '仍然关闭自动清除',
        note: '建议保留 20 秒自动清除。此设置可随时在「设置 → 锁定与剪贴板」中恢复。',
        onConfirm: function () {
          S.settings.clipClear = 0;
          S.ui.dirty = true;
          render();
        }
      });
      e.target.value = String(S.settings.clipClear);
      return;
    }
    S.settings.clipClear = val;
    S.ui.dirty = true;
    toast('剪贴板将在复制后 ' + val + ' 秒清除', 'neutral', 'clock');
  }

  var bar = q('.dirtybar');
  if (bar) bar.classList.add('is-on');
});

/* ---------- 评审导航 ---------- */
function pageForPath(path) {
  if (path === '/vault') return location.hash.indexOf('gen=1') >= 0 ? 'P-07' : 'P-03';
  if (path.indexOf('/system') === 0) return 'P-04';
  if (path.indexOf('/env') === 0) return 'P-05';
  if (path.indexOf('/account') === 0) return 'P-06';
  var found = null;
  REVIEW_PAGES.forEach(function (pg) {
    if (pg.route.split('?')[0] === path) found = pg.id;
  });
  return found;
}
function buildReviewBar() {
  var rb = q('#reviewbar');
  if (!rb) return;
  var currentPage = pageForPath(S.route.path);
  var page = REVIEW_PAGES.filter(function (p) { return p.id === currentPage; })[0] || REVIEW_PAGES[0];
  var currentHash = location.hash.replace(/^#/, '') || '/init';
  var stateIdx = 0;
  page.states.forEach(function (s, i) { if (s[1] === currentHash) stateIdx = i; });

  rb.classList.toggle('is-collapsed', !S.ui.rbOpen);
  rb.innerHTML =
    '<button class="rb-handle" data-rb="toggle" title="展开页面与状态导航（~）">评审 <kbd>~</kbd></button>' +
    '<div class="rb-head"><b>静匣原型导航</b><span class="rb-tag">评审专用 · 非产品界面</span>' +
      '<button data-rb="collapse" aria-label="收起导航" title="收起">×</button></div>' +
    '<div class="rb-body">' +
      '<select id="rbPage" aria-label="选择页面">' +
        REVIEW_PAGES.map(function (p) {
          return '<option value="' + p.id + '"' + (p.id === page.id ? ' selected' : '') + '>' + p.id + ' ' + p.name + '</option>';
        }).join('') +
      '</select>' +
      '<select id="rbState" aria-label="选择页面状态">' +
        page.states.map(function (s, i) {
          return '<option value="' + s[1] + '"' + (i === stateIdx ? ' selected' : '') + '>' + s[0] + '</option>';
        }).join('') +
      '</select>' +
      '<button class="rb-btn' + (document.body.classList.contains('is-min') ? ' is-on' : '') + '" data-rb="min">最小窗口 960×640</button>' +
      '<button class="rb-btn" data-rb="reset">重置数据</button>' +
    '</div>' +
    '<div class="rb-hint">按 ~ 展开 / 收起 · 共 15 个页面 · 状态为可直达路由</div>';

  q('#rbPage', rb).addEventListener('change', function (e) {
    var pg = REVIEW_PAGES.filter(function (p) { return p.id === e.target.value; })[0];
    if (pg) navigate(pg.states[0][1]);
  });
  q('#rbState', rb).addEventListener('change', function (e) {
    navigate(e.target.value);
  });
  rb.addEventListener('click', function (e) {
    var b = e.target.closest('[data-rb]');
    if (!b) return;
    if (b.dataset.rb === 'toggle') { S.ui.rbOpen = true; rb.classList.remove('is-collapsed'); }
    if (b.dataset.rb === 'collapse') { S.ui.rbOpen = false; rb.classList.add('is-collapsed'); }
    if (b.dataset.rb === 'min') {
      document.body.classList.toggle('is-min');
      b.classList.toggle('is-on');
    }
    if (b.dataset.rb === 'reset') {
      initDB('full');
      S.ui.dataMode = 'full';
      S.ui.dirty = false;
      S.ui.restoreFile = false;
      S.ui.revealed = null;
      S.settings = { autoLock: 5, clipClear: 20, lockOnMinimize: false, backupOnSave: true, backupKeep: 5, theme: 'light' };
      lastActivity = Date.now();
      navigate('/vault');
      toast('演示数据已重置', 'neutral', 'refresh');
    }
  });
}

/* ---------- 启动 ---------- */
function boot() {
  S.route = parseRoute();
  initDB('full');
  S.ui.dataMode = 'full';
  var p = S.route.params;
  if (p.get('state') === 'empty') { initDB('empty'); S.ui.dataMode = 'empty'; }
  else if (p.get('state') === 'systems') { initDB('systems'); S.ui.dataMode = 'systems'; }
  buildReviewBar();
  render();
}
window.addEventListener('hashchange', function () {
  S.route = parseRoute();
  hidePassword();
  render();
  lastActivity = Date.now();
});
boot();
