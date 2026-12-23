/* 静匣 StillVault · 原型公共层：状态、图标、提示、弹窗、剪贴板 */
'use strict';

var appEl = document.getElementById('appwin');
var toastLayer = document.getElementById('toastLayer');

var S = {
  route: { path: '/init', params: new URLSearchParams('') },
  db: null,
  settings: {
    autoLock: 5,
    clipClear: 20,
    lockOnMinimize: false,
    backupOnSave: true,
    backupKeep: 5,
    theme: 'light'
  },
  ui: {
    sysId: null,
    envId: null,
    accId: null,
    filterType: '全部类型',
    revealed: null,
    revealTimer: null,
    dirty: false,
    searchScope: 'all',
    searchQuery: '',
    searchIndex: -1,
    gen: { len: 20, upper: true, lower: true, digits: true, symbols: true, exclude: true, value: '' },
    genTarget: 'vault',
    importStep: 1,
    backupTab: 'export',
    settingsTab: 'security',
    rbOpen: false,
    timers: []
  },
  clip: { on: false, left: 0, total: 20, label: '', timer: null, token: '' }
};

/* ---------- 基础工具 ---------- */
function esc(s) {
  return String(s == null ? '' : s).replace(/[&<>"']/g, function (c) {
    return { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c];
  });
}
function icon(name, cls) {
  return '<svg class="ic ' + (cls || '') + '" aria-hidden="true"><use href="#i-' + name + '"></use></svg>';
}
function clone(o) { return JSON.parse(JSON.stringify(o)); }
function q(sel, root) { return (root || document).querySelector(sel); }
function qa(sel, root) { return Array.prototype.slice.call((root || document).querySelectorAll(sel)); }
function pad2(n) { return n < 10 ? '0' + n : '' + n; }

function currentTime() {
  var d = new Date();
  return d.getFullYear() + '-' + pad2(d.getMonth() + 1) + '-' + pad2(d.getDate()) + ' ' + pad2(d.getHours()) + ':' + pad2(d.getMinutes());
}

/* ---------- 元数据 ---------- */
function typeMeta(name) {
  for (var i = 0; i < SYSTEM_TYPES.length; i++) if (SYSTEM_TYPES[i].name === name) return SYSTEM_TYPES[i];
  return { name: name || '其他', icon: 'box' };
}
function envMeta(preset) {
  for (var i = 0; i < ENV_PRESETS.length; i++) if (ENV_PRESETS[i].name === preset) return ENV_PRESETS[i];
  return { name: preset || '自定义', icon: 'folder', cls: 'custom' };
}
function envChip(env) {
  var m = envMeta(env.preset);
  return '<span class="chip chip-env-' + m.cls + '">' + icon(m.icon) + esc(env.name) + '</span>';
}
function typeChip(type) {
  var m = typeMeta(type);
  return '<span class="chip">' + icon(m.icon) + esc(type || '其他') + '</span>';
}

/* ---------- 数据访问 ---------- */
function initDB(mode) {
  S.db = clone(SEED);
  if (mode === 'empty') {
    S.db.systems = [];
  } else if (mode === 'systems') {
    S.db.systems.forEach(function (s) { s.envs = []; });
  }
  S.ui.sysId = null; S.ui.envId = null; S.ui.accId = null;
  S.ui.filterType = '全部类型';
}
function getSystems() {
  var list = S.db ? S.db.systems : [];
  if (S.ui.filterType && S.ui.filterType !== '全部类型') {
    list = list.filter(function (s) { return s.type === S.ui.filterType; });
  }
  return list;
}
function findSystem(id) { return (S.db.systems || []).filter(function (s) { return s.id === id; })[0] || null; }
function findEnv(sys, id) { return sys && (sys.envs || []).filter(function (e) { return e.id === id; })[0] || null; }
function findAccount(sys, env, id) {
  return env && (env.accounts || []).filter(function (a) { return a.id === id; })[0] || null;
}
function accountCount(system) {
  return (system.envs || []).reduce(function (n, e) { return n + (e.accounts || []).length; }, 0);
}
function locate(accId) {
  var out = null;
  (S.db.systems || []).forEach(function (s) {
    (s.envs || []).forEach(function (e) {
      (e.accounts || []).forEach(function (a) {
        if (a.id === accId) out = { sys: s, env: e, acc: a };
      });
    });
  });
  return out;
}
function selectedContext() {
  var sys = findSystem(S.ui.sysId);
  var env = findEnv(sys, S.ui.envId);
  var acc = findAccount(sys, env, S.ui.accId);
  return { sys: sys, env: env, acc: acc };
}
function ensureSelection() {
  var systems = S.db.systems || [];
  if (!systems.length) { S.ui.sysId = S.ui.envId = S.ui.accId = null; return; }
  var sys = findSystem(S.ui.sysId) || systems[0];
  S.ui.sysId = sys.id;
  var env = findEnv(sys, S.ui.envId);
  if (!env && sys.envs && sys.envs.length) env = sys.envs[0];
  S.ui.envId = env ? env.id : null;
  var acc = findAccount(sys, env, S.ui.accId);
  if (!acc && env && env.accounts && env.accounts.length) acc = env.accounts[0];
  S.ui.accId = acc ? acc.id : null;
}

/* ---------- 提示 ---------- */
function toast(msg, kind, ic) {
  var el = document.createElement('div');
  el.className = 'toast' + (kind === 'danger' ? ' is-danger' : kind === 'neutral' ? ' is-neutral' : '');
  el.innerHTML = icon(ic || (kind === 'danger' ? 'alert' : kind === 'neutral' ? 'info' : 'check-circle')) + '<div>' + msg + '</div>';
  toastLayer.appendChild(el);
  setTimeout(function () {
    el.style.transition = 'opacity .18s ease, transform .18s ease';
    el.style.opacity = '0';
    el.style.transform = 'translateY(4px)';
    setTimeout(function () { el.remove(); }, 200);
  }, kind === 'danger' ? 5200 : 3200);
}

/* ---------- 弹窗 ---------- */
function openDialog(opts) {
  closeDialog();
  var scrim = document.createElement('div');
  scrim.className = 'scrim';
  scrim.id = 'dlgScrim';
  scrim.innerHTML =
    '<section class="dialog ' + (opts.cls || '') + '" role="dialog" aria-modal="true" aria-labelledby="dlgTitle">' +
      '<header class="dialog-hd">' +
        '<div><h2 id="dlgTitle">' + (opts.title || '') + '</h2>' +
        (opts.sub ? '<div class="sub">' + opts.sub + '</div>' : '') + '</div>' +
        '<button class="icon-btn" data-act="close-dialog" aria-label="关闭">' + icon('x') + '</button>' +
      '</header>' +
      '<div class="dialog-bd">' + (opts.body || '') + '</div>' +
      (opts.footer ? '<footer class="dialog-ft">' + opts.footer + '</footer>' : '') +
    '</section>';
  appEl.appendChild(scrim);
  scrim.addEventListener('mousedown', function (e) {
    if (e.target === scrim) closeDialog(true);
  });
  var target = scrim.querySelector('[data-autofocus]') || scrim.querySelector('input,select,textarea,button');
  if (target) setTimeout(function () { target.focus(); }, 30);
  if (opts.onMount) opts.onMount(scrim);
  return scrim;
}
function closeDialog(silent) {
  var el = q('#dlgScrim');
  if (!el) return;
  if (S.dialogOnClose && !silent) { S.dialogOnClose(); }
  S.dialogOnClose = null;
  el.remove();
}

/* 危险操作统一模式：后果说明 → 确认 → 反馈 */
function confirmDanger(opts) {
  var bullets = (opts.bullets || []).map(function (b) { return '<li>' + b + '</li>'; }).join('');
  var needText = !!opts.requireText;
  openDialog({
    title: opts.title,
    cls: 'is-narrow',
    body:
      '<div class="danger-block">' + icon('alert') + '<div>' +
        '<div class="db-title">' + (opts.headline || '此操作不可撤销') + '</div>' +
        '<ul>' + bullets + '</ul>' +
      '</div></div>' +
      (needText ?
        '<div class="field"><label class="label" for="dangerInput">请输入 <b>' + esc(opts.requireText) + '</b> 以确认</label>' +
        '<input class="input" id="dangerInput" autocomplete="off" spellcheck="false" placeholder="' + esc(opts.requireText) + '" data-autofocus>' +
        '<div class="field-help">名称需完全一致，包括空格与大小写。</div></div>' : '') +
      (opts.note ? '<div class="notice notice-neutral">' + icon('info') + '<div>' + opts.note + '</div></div>' : ''),
    footer:
      '<button class="btn" data-act="close-dialog">取消</button>' +
      '<button class="btn btn-danger" id="dangerOk"' + (needText ? ' disabled' : '') + '>' + (opts.confirmText || '确认删除') + '</button>',
    onMount: function (scrim) {
      var input = q('#dangerInput', scrim);
      var ok = q('#dangerOk', scrim);
      if (input) {
        var check = function () { ok.disabled = input.value.trim() !== opts.requireText; };
        input.addEventListener('input', check);
        input.addEventListener('keydown', function (e) { if (e.key === 'Enter' && !ok.disabled) ok.click(); });
      }
      ok.addEventListener('click', function () {
        closeDialog(true);
        if (opts.onConfirm) opts.onConfirm();
      });
    }
  });
}

/* ---------- 剪贴板 ---------- */
function maskText(pw) {
  var n = Math.min(Math.max(String(pw || '').length, 8), 16);
  return new Array(n + 1).join('•');
}
function updateClipChip() {
  var chip = q('#clipChip');
  if (!chip) return;
  if (!S.clip.on) { chip.classList.remove('is-on'); chip.innerHTML = ''; return; }
  chip.classList.add('is-on');
  if (S.clip.total <= 0) {
    chip.innerHTML = icon('alert') + '<span>' + esc(S.clip.label) + ' · 不自动清除</span>';
    return;
  }
  var pct = Math.max(0, Math.min(1, S.clip.left / S.clip.total));
  chip.innerHTML = icon('clock') + '<span>' + esc(S.clip.label) + ' ' + S.clip.left + 's</span>' +
    '<span class="bar"><i style="transform:scaleX(' + pct.toFixed(2) + ')"></i></span>';
}
function startClipTimer() {
  if (S.clip.timer) clearInterval(S.clip.timer);
  S.clip.timer = setInterval(function () {
    S.clip.left -= 1;
    if (S.clip.left <= 0) {
      clearInterval(S.clip.timer);
      S.clip.timer = null;
      S.clip.on = false;
      /* 真实实现需先校验剪贴板内容仍为本应用写入值，再清空 */
      try {
        if (navigator.clipboard && window.isSecureContext) navigator.clipboard.writeText('');
      } catch (e) { /* 原型忽略 */ }
      updateClipChip();
      toast('剪贴板已清除', 'neutral', 'check-circle');
    } else {
      updateClipChip();
    }
  }, 1000);
}
function copyValue(text, label) {
  try {
    if (navigator.clipboard && window.isSecureContext) navigator.clipboard.writeText(text);
  } catch (e) { /* 原型在 file:// 下无法写入剪贴板，忽略 */ }
  var secs = Number(S.settings.clipClear);
  S.clip.on = true;
  S.clip.label = label;
  if (!secs || secs <= 0) {
    S.clip.total = 0;
    S.clip.left = 0;
    if (S.clip.timer) { clearInterval(S.clip.timer); S.clip.timer = null; }
    updateClipChip();
    toast(label + '已复制。剪贴板不会自动清除，请用后立即覆盖。', 'danger', 'alert');
    return;
  }
  S.clip.total = secs;
  S.clip.left = secs;
  startClipTimer();
  updateClipChip();
  toast(label + '已复制，' + secs + ' 秒后自动清除剪贴板', 'success', 'copy');
  var det = q('#secretDetail');
  if (det) det.classList.add('is-copied');
}

/* ---------- 密码显示 ---------- */
function revealPassword(accId) {
  S.ui.revealed = accId;
  if (S.ui.revealTimer) clearTimeout(S.ui.revealTimer);
  S.ui.revealTimer = setTimeout(function () {
    S.ui.revealed = null;
    S.ui.revealTimer = null;
    render();
  }, 10000);
}
function hidePassword() {
  if (S.ui.revealTimer) clearTimeout(S.ui.revealTimer);
  S.ui.revealTimer = null;
  S.ui.revealed = null;
}

/* ---------- 密码生成 ---------- */
function genPassword(cfg) {
  var upper = 'ABCDEFGHJKLMNPQRSTUVWXYZ';
  var lower = 'abcdefghijkmnopqrstuvwxyz';
  var digits = '23456789';
  var symbols = '!@#$%^&*-_=+?';
  var all = '';
  if (cfg.upper) all += upper;
  if (cfg.lower) all += lower;
  if (cfg.digits) all += digits;
  if (cfg.symbols) all += symbols;
  if (!cfg.exclude) {
    if (cfg.upper) all = all.replace('GHJK', 'GHJK') + 'I';
    all += cfg.upper ? 'IO' : '';
    all += cfg.lower ? 'l' : '';
    all += cfg.digits ? '01' : '';
  }
  if (!all) all = lower;
  var out = [];
  var rs = new Uint32Array(cfg.len);
  if (window.crypto && window.crypto.getRandomValues) window.crypto.getRandomValues(rs);
  else for (var k = 0; k < cfg.len; k++) rs[k] = Math.floor(Math.random() * 4294967296);
  for (var i = 0; i < cfg.len; i++) out.push(all[rs[i] % all.length]);
  return out.join('');
}
function strengthOf(pw) {
  var score = 0;
  if (!pw) return { score: 0, label: '—', cls: 'low' };
  if (pw.length >= 12) score++;
  if (pw.length >= 20) score++;
  if (/[a-z]/.test(pw) && /[A-Z]/.test(pw)) score++;
  if (/\d/.test(pw)) score++;
  if (/[^A-Za-z0-9]/.test(pw)) score++;
  var label = score <= 2 ? '偏弱' : score === 3 ? '一般' : score === 4 ? '较强' : '很强';
  var cls = score <= 2 ? 'low' : score === 3 ? 'mid' : '';
  return { score: Math.min(score, 4), label: label, cls: cls };
}

/* ---------- 路由 ---------- */
function navigate(hash) {
  hidePassword();
  if (location.hash === '#' + hash) { render(); return; }
  location.hash = hash;
}
function parseRoute() {
  var h = location.hash.replace(/^#/, '') || '/init';
  var parts = h.split('?');
  return { path: parts[0] || '/init', params: new URLSearchParams(parts[1] || '') };
}
function clearPageTimers() {
  (S.ui.timers || []).forEach(function (t) { clearTimeout(t); clearInterval(t); });
  S.ui.timers = [];
}
function later(fn, ms) {
  var t = setTimeout(fn, ms);
  S.ui.timers.push(t);
  return t;
}
