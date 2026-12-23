/* 静匣 StillVault · 认证与异常页面：初始化 / 解锁 / 锁定 / 恢复 / 关于 */
'use strict';

function strengthMeter(pw, id) {
  var st = strengthOf(pw);
  var segs = '';
  for (var i = 0; i < 4; i++) segs += '<i class="' + (i < st.score ? 'on' : '') + '"></i>';
  return '<div class="strength-bar ' + st.cls + '" id="' + (id || 'strengthBar') + '">' + segs + '</div>' +
    '<div class="strength-label"><span>强度：<b id="' + (id || 'strengthBar') + 'Label">' + st.label + '</b></span><span id="' + (id || 'strengthBar') + 'Hint">' + (pw ? pw.length + ' 个字符' : '至少 12 个字符') + '</span></div>';
}

function authFrame(inner, opts) {
  return titlebar(false, opts || {}) + '<div class="appbody">' + inner + '</div>';
}

/* ================= P-01 初始化向导 ================= */
function viewInit(p) {
  var step = parseInt(p.get('step') || '1', 10);
  if (!(step >= 1 && step <= 4)) step = 1;
  var state = p.get('state') || '';
  var dots = '';
  for (var i = 1; i <= 4; i++) dots += '<i class="' + (i <= step ? 'on' : '') + '"></i>';

  var content = '';

  if (step === 1) {
    var pathFail = state === 'pathfail';
    content =
      '<div class="su-step">第 1 步 / 共 4 步 · 库文件位置</div>' +
      '<h1>先决定密码库放在哪里</h1>' +
      '<p class="su-desc">库文件是一个加密封装文件，只保存在你选择的文件夹里。静匣不会上传、同步或以任何方式把它发送到这台电脑之外。</p>' +
      '<div class="setup-form">' +
        '<div class="field">' +
          '<label class="label" id="vaultPathLabel">库文件位置</label>' +
          '<div class="path-box' + (pathFail ? ' is-error' : '') + '" id="vaultPath" tabindex="0" role="textbox" aria-readonly="true" aria-labelledby="vaultPathLabel">' +
            icon('folder') + '<span>' + esc(VAULT_PATH) + '</span></div>' +
          '<div class="row-between" style="margin-top:6px;align-items:flex-start">' +
            '<div class="field-help grow">默认位于「文档」目录下，仅当前 Windows 账户可读写。建议不要放在同步盘或共享目录中。</div>' +
            '<button class="btn btn-sm" data-act="pick-path">更改位置…</button>' +
          '</div>' +
        '</div>' +
        (pathFail ?
          '<div class="auth-error is-on" style="margin-bottom:14px"><div class="notice notice-danger">' + icon('alert') +
            '<div><b>无法在此位置创建库文件。</b><br>系统返回：拒绝访问（0x80070005）。可能是文件夹只读、被其他程序占用，或当前账户没有写入权限。静匣没有写入任何内容，原文件未受影响。<br>请更换到「文档」或桌面下的文件夹后重试。</div></div></div>' : '') +
        '<div class="notice notice-info">' + icon('info') +
          '<div>库文件格式版本 3，采用认证加密。忘记主密码后无法恢复，这是安全模型的一部分，下一步会再次确认。</div>' +
        '</div>' +
      '</div>' +
      '<div class="setup-foot">' +
        '<span class="left">磁盘可用空间 182 GB</span>' +
        '<button class="btn btn-primary" data-act="init-next" data-step="2">下一步</button>' +
      '</div>' +
      '<div class="setup-dots">' + dots + '</div>';
  } else if (step === 2) {
    var weak = state === 'weak';
    var mismatch = state === 'mismatch';
    var prePw = weak ? '12345678' : (mismatch ? 'StillVault-2026' : '');
    content =
      '<div class="su-step">第 2 步 / 共 4 步 · 主密码</div>' +
      '<h1>设置主密码</h1>' +
      '<p class="su-desc">主密码是打开这个库的唯一钥匙，只在本机内存中用于派生密钥，不会被保存，也不会离开这台电脑。</p>' +
      '<div class="setup-form">' +
        '<div class="field">' +
          '<label class="label" for="newPw">主密码 <span class="req">*</span></label>' +
          '<div class="input-affix">' +
            '<input class="input' + (weak || mismatch ? ' is-error' : '') + '" id="newPw" type="password" value="' + esc(prePw) + '" autocomplete="new-password" data-autofocus>' +
            '<button class="icon-btn" data-act="toggle-input-pw" data-target="newPw" aria-label="显示主密码">' + icon('eye') + '</button>' +
          '</div>' +
          '<div class="field-error' + (weak ? ' is-on' : '') + '" id="pwLenErr">' + icon('alert') + '<span>主密码至少需要 12 个字符。</span></div>' +
          '<div id="strengthWrap" style="margin-top:8px">' + strengthMeter(prePw, 'initStrength') + '</div>' +
          '<div class="pw-rules">' +
            '<div class="pw-rule ' + (prePw.length >= 12 ? 'is-ok' : '') + '">' + icon(prePw.length >= 12 ? 'check-circle' : 'info') + '至少 12 个字符</div>' +
            '<div class="pw-rule ' + (/[a-z]/.test(prePw) && /[A-Z]/.test(prePw) ? 'is-ok' : '') + '">' + icon(/[a-z]/.test(prePw) && /[A-Z]/.test(prePw) ? 'check-circle' : 'info') + '同时包含大小写字母</div>' +
            '<div class="pw-rule ' + (/\d/.test(prePw) ? 'is-ok' : '') + '">' + icon(/\d/.test(prePw) ? 'check-circle' : 'info') + '包含数字或符号</div>' +
          '</div>' +
        '</div>' +
        '<div class="field">' +
          '<label class="label" for="newPw2">确认主密码 <span class="req">*</span></label>' +
          '<input class="input' + (mismatch ? ' is-error' : '') + '" id="newPw2" type="password" value="' + esc(mismatch ? 'StillVault-2025' : '') + '" autocomplete="new-password">' +
          '<div class="field-error' + (mismatch ? ' is-on' : '') + '" id="pwMatchErr">' + icon('alert') + '<span>两次输入的主密码不一致，请重新输入。</span></div>' +
        '</div>' +
        '<div class="notice notice-neutral">' + icon('key') +
          '<div>建议使用一句只有你知道的长短语，或用密码生成器生成后离线保管。主密码不进入系统剪贴板历史。</div>' +
        '</div>' +
      '</div>' +
      '<div class="setup-foot">' +
        '<button class="btn btn-ghost" data-act="init-next" data-step="1">' + icon('arrow-left') + '上一步</button>' +
        '<span class="left"></span>' +
        '<button class="btn btn-primary" data-act="init-next" data-step="3">下一步</button>' +
      '</div>' +
      '<div class="setup-dots">' + dots + '</div>';
  } else if (step === 3) {
    var unchecked = state === 'unchecked';
    content =
      '<div class="su-step">第 3 步 / 共 4 步 · 风险确认</div>' +
      '<h1>请确认你理解这一点</h1>' +
      '<p class="su-desc">静匣没有服务器，也没有任何后门。主密码一旦遗忘，库内数据将永久无法打开——没有人能帮你找回，包括开发者。</p>' +
      '<div class="setup-form">' +
        '<div class="danger-block" style="margin-bottom:16px">' + icon('alert') + '<div>' +
          '<div class="db-title">忘记主密码 = 数据永久丢失</div>' +
          '<ul>' +
            '<li>主密码不被保存，无法通过邮箱、手机号或任何账号找回。</li>' +
            '<li>库内数据以认证加密保存，没有主密码就无法解密。</li>' +
            '<li>请把主密码记在只有你能拿到的地方，并定期导出加密备份。</li>' +
          '</ul>' +
        '</div></div>' +
        '<label class="check" style="margin-bottom:8px">' +
          '<input type="checkbox" id="riskAck"' + (state === 'riskok' ? ' checked' : '') + '>' +
          '<span>我已理解：忘记主密码后无法找回，且没有任何后门或厂商协助。</span>' +
        '</label>' +
        '<div class="field-error' + (unchecked ? ' is-on' : '') + '" id="riskErr" style="margin-top:2px">' + icon('alert') +
          '<span>请先勾选上方确认项，才能创建密码库。</span></div>' +
      '</div>' +
      '<div class="setup-foot">' +
        '<button class="btn btn-ghost" data-act="init-next" data-step="2">' + icon('arrow-left') + '上一步</button>' +
        '<span class="left"></span>' +
        '<button class="btn btn-primary" data-act="init-create">创建密码库</button>' +
      '</div>' +
      '<div class="setup-dots">' + dots + '</div>';
  } else {
    content =
      '<div class="su-step">第 4 步 / 共 4 步 · 创建</div>' +
      '<h1>正在创建加密库</h1>' +
      '<p class="su-desc">正在派生密钥、生成库文件并写入初始结构。此过程不产生任何临时明文文件。</p>' +
      '<div class="setup-form">' +
        '<div class="panel" style="max-width:460px">' +
          '<div class="progress-row" style="margin-bottom:14px"><span class="spinner"></span><span class="grow">正在创建，请稍候…</span><span class="pct" id="initPct">0%</span></div>' +
          '<div class="progress"><i id="initBar" style="width:4%"></i></div>' +
          '<div style="margin-top:16px;display:flex;flex-direction:column;gap:8px">' +
            '<div class="pw-rule is-ok">' + icon('check-circle') + '密钥已派生（KDF 参数随库存储）</div>' +
            '<div class="pw-rule" id="initStep2">' + icon('clock') + '写入加密库文件…</div>' +
            '<div class="pw-rule" id="initStep3">' + icon('clock') + '生成首份滚动备份…</div>' +
          '</div>' +
        '</div>' +
        '<div class="notice notice-info" style="margin-top:14px;max-width:460px">' + icon('info') +
          '<div>创建完成后会直接进入主工作区。库文件位于上方所选位置，请勿用手工编辑或同步工具改写它。</div>' +
        '</div>' +
      '</div>' +
      '<div class="setup-dots">' + dots + '</div>';
  }

  var body =
    '<div class="setup-body">' +
      '<aside class="setup-aside">' +
        '<div class="sa-brand"><span class="brandmark">' + icon('vault') + '</span><div><b>静匣</b><br><span>StillVault</span></div></div>' +
        '<h2>只属于这台电脑的<br>加密密码匣</h2>' +
        '<p>没有账号、没有同步、没有云端。你的凭据只在解锁期间存在，锁定即释放。</p>' +
        '<div class="sa-points">' +
          '<div class="sa-point">' + icon('shield') + '<div>完全离线运行<br>不发起任何网络连接</div></div>' +
          '<div class="sa-point">' + icon('key') + '<div>主密码派生密钥<br>明文不落盘</div></div>' +
          '<div class="sa-point">' + icon('file-lock') + '<div>原子写入 + 滚动备份<br>断电也不损坏库</div></div>' +
        '</div>' +
      '</aside>' +
      '<div class="setup-main">' + content + '</div>' +
    '</div>';
  return authFrame(body);
}

/* ================= P-02 解锁页 ================= */
function viewUnlock(p) {
  var state = p.get('state') || '';
  var missing = state === 'missing';
  var error = state === 'error';
  var throttle = state === 'throttle';
  var typing = state === 'typing';
  var busy = state === 'busy';

  var card;

  if (busy) {
    card =
      '<div class="auth-card">' +
        '<div class="auth-mark" style="background:linear-gradient(150deg,#A8701A,#7A4A00)">' + icon('lock') + '</div>' +
        '<h1>库文件正在使用中</h1>' +
        '<p class="auth-sub">另一个静匣实例已打开此库。为避免两个窗口互相覆盖，本窗口暂不加载数据。</p>' +
        '<div class="auth-path">' + esc(VAULT_PATH) + '</div>' +
        '<div class="notice notice-warn" style="margin-bottom:14px">' + icon('alert') +
          '<div><b>写入锁已生效。</b>请切换到已打开的窗口继续操作；关闭该窗口后可在此重试。静匣不会强制抢占正在写入的库。</div></div>' +
        '<button class="btn btn-primary btn-block" data-act="go" data-route="/unlock">重试</button>' +
        '<button class="btn btn-block" style="margin-top:8px" data-act="quit-app">退出</button>' +
        '<div class="auth-links"><button class="linkbtn" data-act="forgot">忘记主密码？</button></div>' +
      '</div>';
  } else if (missing) {
    card =
      '<div class="auth-card">' +
        '<div class="auth-mark" style="background:linear-gradient(150deg,#7C8582,#5B6462)">' + icon('file-lock') + '</div>' +
        '<h1>未找到库文件</h1>' +
        '<p class="auth-sub">上次使用的库文件不存在，可能已被移动、重命名或删除。</p>' +
        '<div class="auth-path">' + esc(VAULT_PATH) + '</div>' +
        '<div class="notice notice-danger" style="margin-bottom:14px">' + icon('alert') +
          '<div>静匣不会自动创建空库覆盖原位置。请先确认文件是否在回收站或其他文件夹。</div></div>' +
        '<button class="btn btn-primary btn-block" data-act="pick-vault">选择其他库文件…</button>' +
        '<button class="btn btn-block" style="margin-top:8px" data-act="go" data-route="/recovery">打开恢复选项</button>' +
        '<div class="auth-links"><button class="linkbtn" data-act="forgot">忘记主密码？</button></div>' +
      '</div>';
  } else {
    card =
      '<div class="auth-card">' +
        '<div class="auth-mark">' + icon('vault') + '</div>' +
        '<h1>我的密码库</h1>' +
        '<p class="auth-sub">输入主密码以解锁，解锁前不加载任何凭据。</p>' +
        '<div class="auth-path">' + esc(VAULT_PATH) + '</div>' +
        '<div class="field" style="margin-bottom:0">' +
          '<label class="label" for="unlockPw">主密码</label>' +
          '<div class="input-affix">' +
            '<input class="input' + (error ? ' is-error' : '') + '" id="unlockPw" type="password" value="' + (typing ? 'StillVault-2026' : '') + '" ' +
              (throttle ? 'disabled' : '') + ' autocomplete="current-password" placeholder="输入主密码" data-autofocus>' +
            '<button class="icon-btn" data-act="toggle-input-pw" data-target="unlockPw" aria-label="显示主密码">' + icon('eye') + '</button>' +
          '</div>' +
          '<div class="auth-error' + (error || throttle ? ' is-on' : '') + '">' +
            (error ? '<div class="notice notice-danger" style="width:100%">' + icon('alert') +
              '<div><b>主密码错误。</b>请重新输入。已连续错误 3 次，再错 2 次将进入等待。</div></div>' : '') +
            (throttle ? '<div class="notice notice-warn" style="width:100%">' + icon('clock') +
              '<div><b>尝试次数过多。</b>请在 <span id="throttleLeft">00:27</span> 后重试。此限制在重启应用后仍然有效。</div></div>' : '') +
          '</div>' +
        '</div>' +
        '<button class="btn btn-primary btn-block btn-lg" data-act="unlock"' + (throttle || missing ? ' disabled' : '') + '>' +
          (throttle ? '请稍后重试' : '解锁') + '</button>' +
        '<div class="auth-mini"><span>空闲 5 分钟后自动锁定</span><span>Ctrl+L 手动锁定</span></div>' +
        '<div class="auth-links">' +
          '<button class="linkbtn" data-act="forgot">忘记主密码？</button><span class="dot"></span>' +
          '<button class="linkbtn" data-act="go" data-route="/recovery">库文件异常？</button>' +
        '</div>' +
      '</div>';
  }

  var body =
    '<div class="auth-body"><div class="auth-center">' +
      card +
      '<div class="auth-foot">' + icon('shield') + '完全离线 · 不建立任何网络连接</div>' +
    '</div></div>';
  return authFrame(body);
}

/* ================= P-15 锁定遮罩 ================= */
function viewLock(p) {
  var reason = p.get('reason') || 'manual';
  var map = {
    manual: { title: '已手动锁定', text: '你按下了 Ctrl+L。解密数据已从内存释放，剪贴板已清空。', ic: 'lock' },
    idle: { title: '已自动锁定', text: '空闲已达到 5 分钟，静匣自动锁定并释放了已解密的凭据。', ic: 'clock' },
    screen: { title: '已自动锁定', text: '检测到 Windows 锁屏或休眠。恢复会话前需要重新输入主密码。', ic: 'shield' }
  };
  var m = map[reason] || map.manual;
  var now = new Date();
  var time = pad2(now.getHours()) + ':' + pad2(now.getMinutes());

  var body =
    '<div class="lock-body">' +
      '<div class="lock-bg"></div>' +
      '<div class="lock-card">' +
        '<div class="lock-ring">' + icon(m.ic) + '</div>' +
        '<h1>' + m.title + '</h1>' +
        '<div class="lock-reason">' + m.text + '</div>' +
        '<div class="lock-meta">' + icon('clock') + '锁定于 ' + time + ' · 我的密码库</div>' +
        '<button class="btn btn-primary btn-block btn-lg" data-act="go" data-route="/unlock">输入主密码解锁</button>' +
        '<div class="lock-note">' + icon('shield') + '锁定期间不显示任何条目内容</div>' +
      '</div>' +
    '</div>';
  return authFrame(body);
}

/* ================= P-14 异常 / 恢复页 ================= */
function viewRecovery(p) {
  var state = p.get('state') || '';
  var restoring = state === 'restoring';
  var failed = state === 'failed';

  var items = BACKUPS.map(function (b, i) {
    return '<div class="recovery-item">' +
      '<span class="ri-ico">' + icon('file-lock') + '</span>' +
      '<div class="ri-t"><div class="ri-n">' + esc(b.name) + '</div>' +
        '<div class="ri-m">' + b.time + ' · ' + b.size + ' · ' + b.reason + '</div></div>' +
      '<span class="chip" style="color:var(--success-700);background:var(--success-050);border-color:var(--success-border)">' + icon('check') + '校验通过</span>' +
      '<button class="btn btn-sm" data-act="restore-backup" data-index="' + i + '"' + (restoring ? ' disabled' : '') + '>恢复此备份</button>' +
    '</div>';
  }).join('');

  var body =
    '<div class="auth-body"><div class="auth-center" style="justify-content:flex-start;padding-top:26px">' +
      '<div class="recovery-card card">' +
        '<div class="recovery-hd">' +
          '<span class="alarm">' + icon('alert') + '</span>' +
          '<div class="grow"><h1>库文件无法打开</h1>' +
            '<p>完整性校验未通过。为避免覆盖数据，静匣没有加载该文件，也没有写入任何内容。</p></div>' +
        '</div>' +
        '<div class="recovery-body">' +
          '<div class="notice notice-danger" style="margin-bottom:12px">' + icon('alert') +
            '<div><b>检测到 1 处校验失败。</b><br>认证标签不匹配（第 3 页）。原因可能是文件被其他程序改写、存储介质损坏，或写入过程中断。</div>' +
          '</div>' +
          '<div class="kvline"><span class="k">库文件</span><span class="v mono">' + esc(VAULT_PATH) + '</span></div>' +
          '<div class="kvline"><span class="k">最近修改</span><span class="v">2026-12-23 09:41 · 412 KB</span></div>' +
          '<div class="kvline"><span class="k">库格式版本</span><span class="v">3（当前应用支持 1–3）</span></div>' +
          (failed ?
            '<div class="notice notice-danger" style="margin:12px 0">' + icon('x-circle') +
              '<div><b>恢复失败：备份文件不完整。</b><br>该校验和与备份索引不一致，已中止。当前库文件未被修改，你仍可尝试其他备份。</div>' +
            '</div>' : '') +
          (restoring ?
            '<div class="panel" style="margin:12px 0 4px;box-shadow:none">' +
              '<div class="progress-row"><span class="spinner"></span><span class="grow">正在从备份恢复…</span><span class="pct" id="recPct">0%</span></div>' +
              '<div class="progress" style="margin-top:10px"><i id="recBar" style="width:4%"></i></div>' +
              '<div class="small muted" style="margin-top:8px">正在校验备份完整性并写入库文件。请勿关闭应用或断开电源。</div>' +
            '</div>' :
            '<div style="margin:16px 0 8px;display:flex;align-items:center;gap:8px">' +
              '<div style="font-size:var(--fs-12);font-weight:600">可用的滚动备份</div>' +
              '<span class="small muted">共 ' + BACKUPS.length + ' 份 · 保留最近 5 份</span>' +
            '</div>' +
            '<div class="recovery-list">' + items + '</div>' +
            '<div class="field-help" style="margin-top:8px">恢复会先保存当前文件的副本；备份使用其导出时的口令，可能是旧主密码。</div>') +
        '</div>' +
        '<div class="recovery-foot">' +
          '<button class="btn btn-ghost" data-act="diagnostics">' + icon('download') + '导出诊断信息</button>' +
          '<span class="small muted" style="font-size:11px">不含凭据与主密码</span>' +
          '<span style="flex:1"></span>' +
          '<button class="btn" data-act="pick-vault">选择其他库文件…</button>' +
          '<button class="btn" data-act="go" data-route="/unlock">返回解锁</button>' +
        '</div>' +
      '</div>' +
    '</div></div>';
  return authFrame(body);
}

/* ================= P-12 关于与安全说明 ================= */
function viewAbout() {
  var body =
    pageShell(
      '<div class="page-hd"><div class="ph-row">' +
        '<button class="icon-btn" data-act="go" data-route="/vault" aria-label="返回">' + icon('arrow-left') + '</button>' +
        '<div><h1>关于与安全说明</h1><div class="ph-sub">版本信息、离线声明与防护边界</div></div>' +
      '</div></div>' +
      '<div class="page-body"><div class="about-body">' +
        '<div class="about-hero">' +
          '<span class="logo">' + icon('vault') + '</span>' +
          '<div><h1>静匣 StillVault</h1><div class="ver">版本 1.0.0 · 构建 2026.12.18 · Windows x64</div></div>' +
        '</div>' +

        '<div class="about-sec">' +
          '<h2>' + icon('shield') + '完全离线</h2>' +
          '<div class="about-card">' +
            '<p>静匣不包含任何网络功能：没有同步、没有遥测、没有更新检查、没有崩溃上报，也不加载任何在线资源。安装、解锁、备份与恢复均不需要联网。</p>' +
            '<div class="kvline"><span class="k">网络请求</span><span class="v">运行期 0 次（安装包内无网络模块）</span></div>' +
            '<div class="kvline"><span class="k">数据去向</span><span class="v">仅本机库文件与备份文件，路径由你选择</span></div>' +
            '<div class="kvline"><span class="k">更新方式</span><span class="v">手动下载新版本安装包覆盖安装</span></div>' +
          '</div>' +
        '</div>' +

        '<div class="about-sec">' +
          '<h2>' + icon('file-lock') + '本机数据</h2>' +
          '<div class="about-card">' +
            '<div class="kvline"><span class="k">库文件</span><span class="v mono">' + esc(VAULT_PATH) + '</span></div>' +
            '<div class="kvline"><span class="k">格式版本</span><span class="v">3 · 认证加密（AEAD）</span></div>' +
            '<div class="kvline"><span class="k">最近保存</span><span class="v">2026-12-23 09:41 · 412 KB</span></div>' +
            '<div class="kvline"><span class="k">滚动备份</span><span class="v">与库文件同目录，保留最近 5 份</span></div>' +
          '</div>' +
        '</div>' +

        '<div class="about-sec">' +
          '<h2>' + icon('check-circle') + '发布物校验和</h2>' +
          '<div class="about-card">' +
            '<div class="small muted" style="margin-bottom:4px">StillVault-Setup-1.0.0-x64.exe · SHA-256</div>' +
            '<div class="hash" id="hashText">9f2c1a7b4e8d0c53a6b1f9e2d7c4a80b3e6f1d9c2b5a7e4f0d8c6b3a1e9f7d5c</div>' +
            '<div style="margin-top:8px"><button class="btn btn-sm" data-act="copy-hash">' + icon('copy') + '复制校验和</button></div>' +
          '</div>' +
        '</div>' +

        '<div class="about-sec">' +
          '<h2>' + icon('alert') + '威胁模型边界</h2>' +
          '<div class="about-card">' +
            '<p style="margin-bottom:6px"><b>静匣可以防护</b></p>' +
            '<ul>' +
              '<li>库文件被拷走后，在没有主密码的情况下被离线暴力破解；</li>' +
              '<li>离开座位时的短暂接触：启动即锁、空闲自动锁、系统锁屏即锁；</li>' +
              '<li>剪贴板长期残留：复制后定时清空，且不进入系统剪贴板历史；</li>' +
              '<li>写入中断导致库损坏：临时文件 + 原子替换 + 滚动备份。</li>' +
            '</ul>' +
            '<p style="margin:12px 0 6px"><b>静匣明确不防</b></p>' +
            '<ul>' +
              '<li>本机已被恶意软件、Rootkit、键盘记录器或屏幕录制工具控制；</li>' +
              '<li>具备管理员权限的攻击者读取进程内存或进行冷启动取证；</li>' +
              '<li>用户主动泄露、主密码过弱、被肩窥或钓鱼；</li>' +
              '<li>硬件侧信道、供应链攻击，或操作系统本身被攻破。</li>' +
            '</ul>' +
            '<p style="margin-top:10px"><b>忘记主密码无法恢复。</b>没有后门、没有找回流程、没有厂商协助。请定期导出加密备份并妥善保管主密码。</p>' +
          '</div>' +
        '</div>' +

        '<div class="about-sec">' +
          '<h2>' + icon('file') + '许可证与依赖</h2>' +
          '<div class="about-card">' +
            '<p>第三方组件的名称、版本与许可证清单随安装包提供（安装目录 <span class="mono">licenses/</span>），全部为本地依赖，不含任何联网运行时。</p>' +
            '<div class="kvline"><span class="k">应用许可</span><span class="v">StillVault 个人使用许可 1.0</span></div>' +
            '<div class="kvline"><span class="k">库文件归属</span><span class="v">完全归你所有，可自由备份与迁移；卸载默认保留</span></div>' +
          '</div>' +
        '</div>' +
      '</div></div>'
    );
  return appFrame(body);
}
