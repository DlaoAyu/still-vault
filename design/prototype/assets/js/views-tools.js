/* 静匣 StillVault · 设置 / 备份与恢复 / 导入 / 修改主密码 */
'use strict';

/* ================= P-09 设置 ================= */
function viewSettings(p) {
  var tab = p.get('tab') || S.ui.settingsTab || 'security';
  S.ui.settingsTab = tab;
  var state = p.get('state') || '';
  if (state === 'dirty') S.ui.dirty = true;

  var nav = [
    ['security', 'shield', '安全'],
    ['lock', 'clock', '锁定与剪贴板'],
    ['backup', 'download', '备份'],
    ['appearance', 'app', '外观'],
    ['vault', 'file-lock', '库信息']
  ];

  var counts = { sys: S.db.systems.length, env: 0, acc: 0 };
  S.db.systems.forEach(function (s) { counts.env += s.envs.length; counts.acc += accountCount(s); });

  var content = '';

  if (tab === 'security') {
    content =
      '<div class="set-section"><h2>主密码</h2>' +
        '<div class="set-desc">主密码用于派生解锁密钥。修改时会先验证旧密码，再以新密钥重新加密整个库。</div>' +
        '<div class="set-card">' +
          '<div class="set-row"><div class="sr-txt"><div class="sr-title">修改主密码</div>' +
            '<div class="sr-desc">上次修改：2026-03-14 · 建议每 6–12 个月轮换一次</div></div>' +
            '<div class="sr-ctl"><button class="btn" data-act="go" data-route="/password">修改…</button></div></div>' +
          '<div class="set-row"><div class="sr-txt"><div class="sr-title">忘记主密码的处理方式</div>' +
            '<div class="sr-desc">无法找回。没有后门、没有恢复密钥、没有厂商协助。</div></div>' +
            '<div class="sr-ctl"><span class="chip" style="color:var(--danger-600);background:var(--danger-050);border-color:var(--danger-border)">不可恢复</span></div></div>' +
        '</div>' +
      '</div>' +
      '<div class="set-section"><h2>解锁与节流</h2>' +
        '<div class="set-card">' +
          '<div class="set-row"><div class="sr-txt"><div class="sr-title">连续错误后的等待</div>' +
            '<div class="sr-desc">连续 5 次输入错误后进入递增等待，等待状态在重启后仍然有效。</div></div>' +
            '<div class="sr-ctl"><span class="small muted">5 次 / 30 秒起</span></div></div>' +
          '<div class="set-row"><div class="sr-txt"><div class="sr-title">启动时校验库完整性</div>' +
            '<div class="sr-desc">校验失败时进入恢复页，不会以空库覆盖原文件。</div></div>' +
            '<div class="sr-ctl"><label class="switch"><input type="checkbox" checked disabled aria-label="启动时校验库完整性（始终开启）"><span class="track"></span></label></div></div>' +
        '</div>' +
      '</div>' +
      '<div class="set-section"><h2>完全离线</h2>' +
        '<div class="notice notice-info">' + icon('shield') +
          '<div><b>本应用没有任何联网功能。</b>不检查更新、不上报崩溃、不加载在线字体或图标，也不存在账号或云同步入口。升级需要手动下载安装包。</div>' +
        '</div>' +
      '</div>';
  } else if (tab === 'lock') {
    content =
      '<div class="set-section"><h2>自动锁定</h2>' +
        '<div class="set-desc">空闲达到设定时间后自动锁定并释放已解密数据。系统锁屏、休眠或注销时始终立即锁定。</div>' +
        '<div class="set-card">' +
          '<div class="set-row"><div class="sr-txt"><div class="sr-title">空闲自动锁定</div>' +
            '<div class="sr-desc">默认 5 分钟。修改后立即生效。</div></div>' +
            '<div class="sr-ctl"><select class="select" id="setAutoLock">' +
              [1, 3, 5, 10, 15, 30].map(function (n) { return '<option value="' + n + '"' + (S.settings.autoLock === n ? ' selected' : '') + '>' + n + ' 分钟</option>'; }).join('') +
            '</select></div></div>' +
          '<div class="set-row"><div class="sr-txt"><div class="sr-title">最小化时锁定</div>' +
            '<div class="sr-desc">适合共用电脑的场景。默认关闭，避免误锁定打断操作。</div></div>' +
            '<div class="sr-ctl"><label class="switch"><input type="checkbox" id="setMinLock"' + (S.settings.lockOnMinimize ? ' checked' : '') + ' aria-label="最小化时锁定"><span class="track"></span></label></div></div>' +
        '</div>' +
      '</div>' +
      '<div class="set-section"><h2>剪贴板</h2>' +
        '<div class="set-desc">复制密码或用户名后，静匣会定时清空剪贴板，并尽量阻止内容进入系统剪贴板历史与云剪贴板。</div>' +
        '<div class="set-card">' +
          '<div class="set-row"><div class="sr-txt"><div class="sr-title">自动清除时间</div>' +
            '<div class="sr-desc">仅在剪贴板内容仍是静匣写入值时才清除，不会覆盖你后来复制的内容。</div></div>' +
            '<div class="sr-ctl"><select class="select" id="setClip">' +
              [10, 20, 30, 60].map(function (n) { return '<option value="' + n + '"' + (S.settings.clipClear === n ? ' selected' : '') + '>' + n + ' 秒</option>'; }).join('') +
              '<option value="0"' + (S.settings.clipClear === 0 ? ' selected' : '') + '>不自动清除</option>' +
            '</select></div></div>' +
          '<div class="set-row"><div class="sr-txt"><div class="sr-title">复制后显示剩余时间</div>' +
            '<div class="sr-desc">在标题栏持续显示倒计时，结束后提示“剪贴板已清除”。</div></div>' +
            '<div class="sr-ctl"><label class="switch"><input type="checkbox" checked disabled aria-label="复制后显示剩余时间"><span class="track"></span></label></div></div>' +
        '</div>' +
        (S.settings.clipClear === 0 ?
          '<div class="notice notice-warn" style="margin-top:10px">' + icon('alert') +
            '<div><b>当前已关闭自动清除。</b>密码会一直留在剪贴板中，可能被其他程序读取。建议保持 20 秒自动清除。</div></div>' : '') +
      '</div>';
  } else if (tab === 'backup') {
    content =
      '<div class="set-section"><h2>自动备份</h2>' +
        '<div class="set-desc">每次写入前自动生成滚动备份，保留最近 5 份。备份与库文件同目录，本身同样加密。</div>' +
        '<div class="set-card">' +
          '<div class="set-row"><div class="sr-txt"><div class="sr-title">保存前自动备份</div>' +
            '<div class="sr-desc">强烈建议保持开启，用于应对写入中断或误删除。</div></div>' +
            '<div class="sr-ctl"><label class="switch"><input type="checkbox" id="setBackupOnSave"' + (S.settings.backupOnSave ? ' checked' : '') + ' aria-label="保存前自动备份"><span class="track"></span></label></div></div>' +
          '<div class="set-row"><div class="sr-txt"><div class="sr-title">保留份数</div>' +
            '<div class="sr-desc">超过份数后自动删除最旧的一份。</div></div>' +
            '<div class="sr-ctl"><select class="select" id="setKeep">' +
              [3, 5, 10].map(function (n) { return '<option' + (S.settings.backupKeep === n ? ' selected' : '') + '>' + n + ' 份</option>'; }).join('') +
            '</select></div></div>' +
          '<div class="set-row"><div class="sr-txt"><div class="sr-title">上次滚动备份</div>' +
            '<div class="sr-desc" id="lastBackup">2026-12-23 09:41 · vault-2026-12-23-0941.svbak</div></div>' +
            '<div class="sr-ctl"><button class="btn" data-act="go" data-route="/backup">查看备份</button></div></div>' +
        '</div>' +
      '</div>' +
      '<div class="set-section"><h2>导出与恢复</h2>' +
        '<div class="set-card">' +
          '<div class="set-row"><div class="sr-txt"><div class="sr-title">加密备份</div>' +
            '<div class="sr-desc">导出为单个 .svbak 文件，可在另一台电脑完整恢复。换机前请先导出。</div></div>' +
            '<div class="sr-ctl"><button class="btn" data-act="go" data-route="/backup">导出…</button></div></div>' +
          '<div class="set-row"><div class="sr-txt"><div class="sr-title">从备份恢复</div>' +
            '<div class="sr-desc">恢复前会预览内容，并自动备份当前库。</div></div>' +
            '<div class="sr-ctl"><button class="btn" data-act="go" data-route="/backup?tab=restore">恢复…</button></div></div>' +
        '</div>' +
      '</div>';
  } else if (tab === 'appearance') {
    content =
      '<div class="set-section"><h2>主题</h2>' +
        '<div class="set-desc">V1.0 提供浅色主题，在 100%–200% 缩放下保持清晰。暗色主题计划在后续版本提供。</div>' +
        '<div class="set-card">' +
          '<div class="set-row"><div class="sr-txt"><div class="sr-title">界面主题</div>' +
            '<div class="sr-desc">当前为浅色主题。切换后立即生效，不需要重启。</div></div>' +
            '<div class="sr-ctl"><select class="select" id="setTheme">' +
              '<option selected>浅色</option><option disabled>跟随系统（V1.1）</option><option disabled>暗色（V1.1）</option>' +
            '</select></div></div>' +
        '</div>' +
      '</div>' +
      '<div class="set-section"><h2>显示</h2>' +
        '<div class="set-card">' +
          '<div class="set-row"><div class="sr-txt"><div class="sr-title">密码默认遮罩</div>' +
            '<div class="sr-desc">密码始终以圆点呈现，显示需显式操作，失焦、切页或锁定后立即复原。</div></div>' +
            '<div class="sr-ctl"><label class="switch"><input type="checkbox" checked disabled aria-label="密码默认遮罩（始终开启）"><span class="track"></span></label></div></div>' +
          '<div class="set-row"><div class="sr-txt"><div class="sr-title">界面语言</div>' +
            '<div class="sr-desc">V1.0 仅提供简体中文。</div></div>' +
            '<div class="sr-ctl"><span class="small muted">简体中文</span></div></div>' +
          '<div class="set-row"><div class="sr-txt"><div class="sr-title">最小窗口</div>' +
            '<div class="sr-desc">960 × 640（设备无关像素），支持 100% / 125% / 150% / 200% 缩放。</div></div>' +
            '<div class="sr-ctl"><span class="small muted">随系统缩放</span></div></div>' +
        '</div>' +
      '</div>';
  } else {
    content =
      '<div class="set-section"><h2>库信息</h2>' +
        '<div class="set-card">' +
          '<div class="set-row"><div class="sr-txt"><div class="sr-title">' + esc(S.db.vault.name) + '</div>' +
            '<div class="sr-desc mono" style="word-break:break-all">' + esc(S.db.vault.path) + '</div></div>' +
            '<div class="sr-ctl"><span class="chip" style="color:var(--success-700);background:var(--success-050);border-color:var(--success-border)">' + icon('check') + '完整</span></div></div>' +
          '<div class="set-row"><div class="sr-txt"><div class="sr-title">条目统计</div>' +
            '<div class="sr-desc">' + counts.sys + ' 个系统 · ' + counts.env + ' 个环境 · ' + counts.acc + ' 个账号</div></div>' +
            '<div class="sr-ctl"><span class="small muted">格式版本 3</span></div></div>' +
          '<div class="set-row"><div class="sr-txt"><div class="sr-title">文件大小</div>' +
            '<div class="sr-desc">最近保存 2026-12-23 09:41</div></div>' +
            '<div class="sr-ctl"><span class="small muted">412 KB</span></div></div>' +
          '<div class="set-row"><div class="sr-txt"><div class="sr-title">创建时间</div>' +
            '<div class="sr-desc">2026-03-14 21:08</div></div>' +
            '<div class="sr-ctl"></div></div>' +
        '</div>' +
      '</div>' +
      '<div class="set-section"><h2>数据主权</h2>' +
        '<div class="notice notice-neutral">' + icon('file') +
          '<div>库文件与备份完全属于你。卸载静匣时默认保留这些文件并提示路径；也可以直接复制到另一台电脑，用主密码解锁。</div>' +
        '</div>' +
      '</div>';
  }

  var layout =
    '<div class="settings-layout">' +
      '<nav class="settings-nav" aria-label="设置分类">' +
        nav.map(function (n) {
          return '<button class="' + (tab === n[0] ? 'is-on' : '') + '" data-act="settings-tab" data-tab="' + n[0] + '">' + icon(n[1]) + n[2] + '</button>';
        }).join('') +
      '</nav>' +
      '<div class="settings-scroll">' + content + '</div>' +
    '</div>';

  var body = '<div class="appbody">' +
    '<div class="page-hd">' +
      '<div class="ph-row"><button class="icon-btn" data-act="go" data-route="/vault" aria-label="返回">' + icon('arrow-left') + '</button>' +
        '<div><h1>设置</h1><div class="ph-sub">所有设置只保存在本机库文件中，不写入云端</div></div>' +
        '<div class="ph-actions"><button class="btn btn-sm" data-act="go" data-route="/vault">关闭</button></div>' +
      '</div>' +
    '</div>' +
    layout +
    '<div class="dirtybar' + (S.ui.dirty ? ' is-on' : '') + '"><span class="grow">' + icon('info') + ' 有未保存的更改</span>' +
      '<button class="btn btn-sm" data-act="settings-discard">放弃更改</button>' +
      '<button class="btn btn-sm btn-primary" data-act="settings-save">保存设置</button></div>' +
  '</div>';
  return appFrame(body);
}

/* ================= P-10 备份与恢复 ================= */
function viewBackup(p) {
  var tab = p.get('tab') || 'export';
  var state = p.get('state') || '';
  if (tab === 'export') S.ui.restoreFile = false;
  if (tab === 'restore' && state === 'preview') S.ui.restoreFile = true;

  var tabs = '<div class="tabs">' +
    '<button class="tab' + (tab === 'export' ? ' is-on' : '') + '" data-act="backup-tab" data-tab="export">导出加密备份</button>' +
    '<button class="tab' + (tab === 'restore' ? ' is-on' : '') + '" data-act="backup-tab" data-tab="restore">从备份恢复</button>' +
  '</div>';

  var content = '';

  if (tab === 'export') {
    if (state === 'exporting') {
      content = '<div class="panel">' +
        '<div class="panel-title">正在导出加密备份</div>' +
        '<div class="panel-sub">先校验库完整性，再写出加密备份文件。不会产生明文临时文件。</div>' +
        '<div class="progress-row" style="margin-top:12px"><span class="spinner"></span><span class="grow">正在校验并写入…</span><span class="pct" id="exportPct">0%</span></div>' +
        '<div class="progress" style="margin-top:10px"><i id="exportBar" style="width:4%"></i></div>' +
        '<div class="notice notice-neutral" style="margin-top:14px">' + icon('shield') + '<div>导出期间库保持只读，其他实例无法写入。</div></div>' +
      '</div>';
    } else if (state === 'exported') {
      content = '<div class="panel">' +
        '<div class="notice notice-success" style="margin-bottom:12px">' + icon('check-circle') +
          '<div><b>加密备份已导出。</b><br>请把文件复制到离线介质（U 盘或加密硬盘），不要放在同步盘或公共共享目录。</div></div>' +
        '<div class="kvline"><span class="k">文件名</span><span class="v mono">StillVault-backup-2026-12-23.svbak</span></div>' +
        '<div class="kvline"><span class="k">位置</span><span class="v mono">D:\\Backup\\StillVault\\StillVault-backup-2026-12-23.svbak</span></div>' +
        '<div class="kvline"><span class="k">大小</span><span class="v">412 KB · 10 个系统 / 15 个环境 / 22 个账号</span></div>' +
        '<div class="kvline"><span class="k">保护方式</span><span class="v">独立口令（不随主密码变更失效）</span></div>' +
        '<div class="kvline"><span class="k">SHA-256</span><span class="v hash">4b7e1c9a2f6d8053c1a9e7b4d2f6058c3a1e9b7d4f2c6a8e0b3d5f7a9c1e4b6d</span></div>' +
        '<div class="btn-row"><button class="btn" data-act="go" data-route="/backup">再导出一份</button>' +
          '<button class="btn btn-primary" data-act="go" data-route="/vault">完成</button></div>' +
      '</div>';
    } else if (state === 'exportfail') {
      content = '<div class="panel">' +
        '<div class="notice notice-danger" style="margin-bottom:12px">' + icon('alert') +
          '<div><b>导出失败：无法写入目标文件夹。</b><br>系统返回：磁盘空间不足（0x80070070）。当前库文件与已有备份未受影响。请清理空间或更换位置后重试。</div></div>' +
        '<div class="field"><label class="label">保存位置</label><div class="path-box">' + icon('folder') + 'D:\\Backup\\StillVault\\</div></div>' +
        '<div class="btn-row"><button class="btn btn-primary" data-act="export-start">重试导出</button>' +
          '<button class="btn" data-act="go" data-route="/vault">取消</button></div>' +
      '</div>';
    } else {
      content = '<div class="panel">' +
        '<div class="panel-title">导出加密备份</div>' +
        '<div class="panel-sub">导出为单个 .svbak 文件，包含全部系统、环境与账号。文件始终加密，不会导出明文。</div>' +
        '<div class="field"><label class="label" for="expPath">保存位置</label>' +
          '<div class="input-group"><input class="input mono" id="expPath" value="D:\\Backup\\StillVault\\StillVault-backup-2026-12-23.svbak" readonly>' +
          '<button class="btn" data-act="pick-export-path">更改…</button></div>' +
          '<div class="field-help">建议放在移动硬盘或另一块物理磁盘，而不是与库文件相同的文件夹。</div>' +
        '</div>' +
        '<div class="field"><label class="label">保护口令</label>' +
          '<div class="radio-row">' +
            '<label class="radio-card"><input type="radio" name="expPass" value="master" checked>' +
              '<span><span class="rc-title">使用当前主密码</span><span class="rc-desc">方便记忆；修改主密码后，旧备份仍需旧主密码打开。</span></span></label>' +
            '<label class="radio-card"><input type="radio" name="expPass" value="custom">' +
              '<span><span class="rc-title">单独设置口令</span><span class="rc-desc">适合长期归档；主密码变更不影响该备份。</span></span></label>' +
          '</div>' +
        '</div>' +
        '<div class="notice notice-info">' + icon('shield') +
          '<div>备份文件本身带有完整性校验。口令一旦遗忘，该备份同样无法恢复。</div></div>' +
        '<div class="btn-row"><button class="btn btn-primary" data-act="export-start">' + icon('download') + '导出加密备份</button>' +
          '<span class="small muted">导出前会先做一次库完整性校验</span></div>' +
      '</div>';
    }
  } else {
    if (state === 'failed') {
      content = '<div class="panel">' +
        '<div class="notice notice-danger" style="margin-bottom:12px">' + icon('alert') +
          '<div><b>恢复失败：备份文件的口令不正确，或文件已损坏。</b><br>当前库文件未被修改，也没有写入任何内容。你仍可使用原来的主密码解锁，或换一份备份重试。</div></div>' +
        '<div class="btn-row"><button class="btn btn-primary" data-act="go" data-route="/backup?tab=restore">选择其他备份</button>' +
          '<button class="btn" data-act="go" data-route="/vault">返回工作区</button></div>' +
      '</div>';
    } else if (state === 'restoring') {
      content = '<div class="panel">' +
        '<div class="panel-title">正在恢复</div>' +
        '<div class="panel-sub">请勿关闭应用或断开电源。恢复中断时会自动回滚到恢复前的库。</div>' +
        '<div class="progress-row" style="margin-top:12px"><span class="spinner"></span><span class="grow">校验备份并写入库文件…</span><span class="pct" id="restorePct">0%</span></div>' +
        '<div class="progress" style="margin-top:10px"><i id="restoreBar" style="width:4%"></i></div>' +
        '<div class="notice notice-neutral" style="margin-top:14px">' + icon('file-lock') + '<div>恢复期间库文件处于独占状态，其他实例无法访问。</div></div>' +
      '</div>';
    } else if (state === 'restored') {
      content = '<div class="panel">' +
        '<div class="notice notice-success" style="margin-bottom:12px">' + icon('check-circle') +
          '<div><b>恢复完成。</b>库内容已替换为备份中的版本，恢复前的库已另存为快照。</div></div>' +
        '<div class="summary-grid"><div class="summary-cell"><div class="sc-num">10</div><div class="sc-label">系统</div></div>' +
          '<div class="summary-cell"><div class="sc-num">15</div><div class="sc-label">环境</div></div>' +
          '<div class="summary-cell"><div class="sc-num">22</div><div class="sc-label">账号</div></div></div>' +
        '<div class="btn-row"><button class="btn btn-primary" data-act="go" data-route="/vault">进入工作区</button></div>' +
      '</div>';
    } else if (S.ui.restoreFile) {
      content = '<div class="panel">' +
        '<div class="panel-title">恢复预览</div>' +
        '<div class="panel-sub">恢复前请确认内容与恢复方式。当前库会自动备份，可回退。</div>' +
        '<div class="dialog-ctx">' + icon('file-lock') + '<span class="mono">D:\\Backup\\StillVault\\StillVault-backup-2026-12-20.svbak</span>' +
          '<span class="chip" style="margin-left:auto;color:var(--success-700);background:var(--success-050);border-color:var(--success-border)">' + icon('check') + '校验通过</span></div>' +
        '<div class="summary-grid"><div class="summary-cell"><div class="sc-num">10</div><div class="sc-label">系统</div></div>' +
          '<div class="summary-cell"><div class="sc-num">15</div><div class="sc-label">环境</div></div>' +
          '<div class="summary-cell"><div class="sc-num">22</div><div class="sc-label">账号</div></div></div>' +
        '<div class="field"><label class="label">恢复方式</label>' +
          '<div class="radio-row">' +
            '<label class="radio-card is-on"><input type="radio" name="restoreMode" value="replace" checked>' +
              '<span><span class="rc-title">覆盖当前库</span><span class="rc-desc">用备份完整替换现有内容。当前库会先另存为快照。</span></span></label>' +
            '<label class="radio-card"><input type="radio" name="restoreMode" value="merge">' +
              '<span><span class="rc-title">与当前库合并</span><span class="rc-desc">保留现有条目，按系统名与环境名匹配后新增。可能产生重名。</span></span></label>' +
          '</div>' +
        '</div>' +
        '<div class="notice notice-warn">' + icon('alert') +
          '<div><b>覆盖会删除当前库中不在此备份里的条目。</b>若不确定，请先导出当前库作为额外备份。</div></div>' +
        '<div class="btn-row"><button class="btn" data-act="restore-cancel">重新选择</button>' +
          '<button class="btn btn-primary" data-act="restore-start">开始恢复</button></div>' +
      '</div>';
    } else {
      content = '<div class="panel">' +
        '<div class="panel-title">从加密备份恢复</div>' +
        '<div class="panel-sub">支持静匣导出的 .svbak 文件。文件校验失败时不会写入当前库。</div>' +
        '<div class="file-drop">' + icon('file-lock') +
          '<b>选择备份文件</b><span>或把 .svbak 文件拖到这里</span>' +
          '<button class="btn btn-sm" data-act="pick-restore" style="margin-top:6px">选择文件…</button></div>' +
        '<div class="notice notice-neutral" style="margin-top:12px">' + icon('info') +
          '<div>恢复前会自动备份当前库，并显示备份中的系统 / 环境 / 账号数量供确认。</div></div>' +
      '</div>';
    }
  }

  var body = '<div class="appbody">' +
    '<div class="page-hd"><div class="ph-row">' +
      '<button class="icon-btn" data-act="go" data-route="/vault" aria-label="返回">' + icon('arrow-left') + '</button>' +
      '<div><h1>备份与恢复</h1><div class="ph-sub">导出可迁移的加密备份，或从备份完整恢复</div></div>' +
      '<div class="ph-actions"><span class="chip">' + icon('shield') + '全程本地处理</span></div>' +
    '</div></div>' +
    '<div class="page-body"><div class="wrap">' + tabs + content + '</div></div>' +
  '</div>';
  return appFrame(body);
}

/* ================= P-11 CSV 导入向导 ================= */
function viewImport(p) {
  var step = parseInt(p.get('step') || '1', 10);
  if (!(step >= 1 && step <= 6)) step = 1;
  var steps = ['选择文件', '列映射', '预览', '重复策略', '导入', '完成'];

  var stepbar = '<div class="stepbar">' + steps.map(function (s, i) {
    var n = i + 1;
    var cls = n === step ? 'is-on' : n < step ? 'is-done' : '';
    return '<div class="step ' + cls + '"><span class="n">' + (n < step ? '✓' : n) + '</span>' + s + '</div>' +
      (i < steps.length - 1 ? '<span class="step-sep"></span>' : '');
  }).join('') + '</div>';

  var content = '';

  if (step === 1) {
    content = '<div class="panel">' +
      '<div class="panel-title">选择 CSV 文件</div>' +
      '<div class="panel-sub">支持 UTF-8 / GBK 编码，首行为表头。导入全过程在本机完成，不产生明文临时文件。</div>' +
      '<div class="file-drop">' + icon('file') +
        '<b>accounts-export.csv</b><span>9 行数据 · 6 列 · UTF-8 · 24 KB</span>' +
        '<div style="display:flex;gap:8px;margin-top:6px"><button class="btn btn-sm" data-act="import-pick">重新选择…</button>' +
        '<button class="btn btn-sm" data-act="import-template">下载模板</button></div></div>' +
      '<div class="notice notice-info" style="margin-top:12px">' + icon('info') +
        '<div>建议先用模板整理数据：至少需要「系统」「环境」「用户名」「密码」四列。密码列会直接加密写入，不会显示在预览中。</div></div>' +
      '<div class="btn-row"><span class="left"></span><button class="btn" data-act="go" data-route="/vault">取消</button>' +
        '<button class="btn btn-primary" data-act="import-next" data-step="2">下一步：列映射</button></div>' +
    '</div>';
  } else if (step === 2) {
    var cols = ['系统', '环境', '用户名', '密码', '地址', '备注'];
    var targets = ['系统名称', '环境名称', '用户名', '密码', '地址 / 主机', '备注'];
    content = '<div class="panel">' +
      '<div class="panel-title">列映射</div>' +
      '<div class="panel-sub">已自动识别 6 列。未映射的列会被忽略；必填字段未映射时无法继续。</div>' +
      '<div class="table-wrap"><table class="data-table"><thead><tr><th style="width:34%">CSV 列</th><th style="width:10%"></th><th>导入为</th><th style="width:26%">示例值</th></tr></thead><tbody>' +
        cols.map(function (c, i) {
          var sample = ['订单库 MySQL', '生产', 'report_bot', '••••••••', 'db-prod.orders.internal', '只读报表机器人'][i];
          return '<tr><td><b>' + c + '</b></td><td class="muted">→</td>' +
            '<td><select class="select" style="height:26px;font-size:12px">' + targets.map(function (t) {
              return '<option' + (t === targets[i] ? ' selected' : '') + '>' + t + '</option>';
            }).join('') + '<option>忽略此列</option></select></td>' +
            '<td class="muted">' + sample + '</td></tr>';
        }).join('') +
      '</tbody></table></div>' +
      '<div class="notice notice-neutral" style="margin-top:12px">' + icon('info') +
        '<div>密码列在预览中始终遮罩。若 CSV 中没有密码列，可为所有导入账号生成随机密码。</div></div>' +
      '<div class="btn-row"><button class="btn" data-act="import-next" data-step="1">' + icon('arrow-left') + '上一步</button>' +
        '<span class="left"></span><button class="btn" data-act="go" data-route="/vault">取消</button>' +
        '<button class="btn btn-primary" data-act="import-next" data-step="3">下一步：预览</button></div>' +
    '</div>';
  } else if (step === 3) {
    content = '<div class="panel">' +
      '<div class="panel-title">预览（前 20 行）</div>' +
      '<div class="panel-sub">共 9 行数据，其中 2 行存在问题。问题行默认跳过，不会写入库。</div>' +
      '<div class="table-wrap"><table class="data-table"><thead><tr><th style="width:44px">行</th><th>系统</th><th>环境</th><th>用户名</th><th>地址</th><th style="width:31%">问题</th></tr></thead><tbody>' +
        IMPORT_ROWS.map(function (r) {
          return '<tr class="' + (r.bad ? 'is-bad' : '') + '"><td class="num">' + r.row + '</td>' +
            '<td>' + (r.name || '<span class="err">（空）</span>') + '</td>' +
            '<td>' + (r.env || '<span class="err">（空）</span>') + '</td>' +
            '<td>' + r.user + '</td><td class="muted">' + r.url + '</td>' +
            '<td class="' + (r.bad ? 'err' : 'muted') + '">' + (r.bad || '—') + '</td></tr>';
        }).join('') +
      '</tbody></table></div>' +
      '<div class="notice notice-warn" style="margin-top:12px">' + icon('alert') +
        '<div><b>第 7、8 行存在错误：</b>系统名或环境为空，无法确定归属；<b>第 10 行</b>用户名与现有账号重复，将按下一步的策略处理。</div></div>' +
      '<div class="btn-row"><button class="btn" data-act="import-next" data-step="2">' + icon('arrow-left') + '上一步</button>' +
        '<span class="left"></span><button class="btn btn-primary" data-act="import-next" data-step="4">下一步：重复策略</button></div>' +
    '</div>';
  } else if (step === 4) {
    content = '<div class="panel">' +
      '<div class="panel-title">重复与归属</div>' +
      '<div class="panel-sub">同名账号的判断依据：同一系统、同一环境下用户名相同（不区分大小写）。</div>' +
      '<div class="field"><label class="label">重复账号处理</label>' +
        '<div class="radio-row">' +
          '<label class="radio-card is-on"><input type="radio" name="dup" checked><span><span class="rc-title">跳过</span><span class="rc-desc">保留库里现有密码，只导入新账号。最安全。</span></span></label>' +
          '<label class="radio-card"><input type="radio" name="dup"><span><span class="rc-title">覆盖</span><span class="rc-desc">用 CSV 中的密码替换现有密码，旧密码进入备份。</span></span></label>' +
          '<label class="radio-card"><input type="radio" name="dup"><span><span class="rc-title">新建副本</span><span class="rc-desc">保留两者，在用户名后加「-2」等后缀。</span></span></label>' +
        '</div>' +
      '</div>' +
      '<div class="field"><label class="label">归属方式</label>' +
        '<div class="radio-row">' +
          '<label class="radio-card is-on"><input type="radio" name="own" checked><span><span class="rc-title">按 CSV 中的系统与环境</span><span class="rc-desc">不存在时自动创建，保留原有层级。</span></span></label>' +
          '<label class="radio-card"><input type="radio" name="own"><span><span class="rc-title">全部导入到指定位置</span><span class="rc-desc">忽略 CSV 的层级，统一放入下方选择的环境。</span></span></label>' +
        '</div>' +
      '</div>' +
      '<div class="notice notice-neutral">' + icon('file-lock') +
        '<div>导入前会自动生成快照备份。导入后不产生任何明文临时文件。</div></div>' +
      '<div class="btn-row"><button class="btn" data-act="import-next" data-step="3">' + icon('arrow-left') + '上一步</button>' +
        '<span class="left"></span><button class="btn btn-primary" data-act="import-next" data-step="5">开始导入</button></div>' +
    '</div>';
  } else if (step === 5) {
    content = '<div class="panel">' +
      '<div class="panel-title">正在导入</div>' +
      '<div class="panel-sub">请勿关闭应用。所有处理都在本机内存中完成。</div>' +
      '<div class="progress-row" style="margin-top:12px"><span class="spinner"></span><span class="grow">正在写入加密库…</span><span class="pct">78%</span></div>' +
      '<div class="progress" style="margin-top:10px"><i style="width:78%"></i></div>' +
      '<div class="kvline" style="margin-top:14px"><span class="k">已处理</span><span class="v">7 / 9 行</span></div>' +
      '<div class="kvline"><span class="k">当前</span><span class="v">对象存储控制台 / 生产 / legacy_archive</span></div>' +
      '<div class="notice notice-info" style="margin-top:12px">' + icon('info') +
        '<div>导入完成后会自动保存并生成一次滚动备份。</div></div>' +
    '</div>';
  } else {
    content = '<div class="panel">' +
      '<div class="notice notice-success" style="margin-bottom:12px">' + icon('check-circle') +
        '<div><b>导入完成。</b>7 个账号已写入，1 个按策略跳过，1 行因数据不完整未导入。</div></div>' +
      '<div class="summary-grid">' +
        '<div class="summary-cell"><div class="sc-num">7</div><div class="sc-label">成功导入</div></div>' +
        '<div class="summary-cell"><div class="sc-num">1</div><div class="sc-label">跳过（重复）</div></div>' +
        '<div class="summary-cell"><div class="sc-num">1</div><div class="sc-label">失败（数据不完整）</div></div>' +
      '</div>' +
      '<div class="panel-title" style="margin-top:6px">需要处理的行</div>' +
      '<div class="table-wrap" style="margin-top:8px"><table class="data-table"><thead><tr><th style="width:52px">行</th><th>内容</th><th style="width:40%">原因</th></tr></thead><tbody>' +
        '<tr><td class="num">7</td><td>unknown_user · 10.0.8.22</td><td class="err">系统名为空</td></tr>' +
        '<tr><td class="num">8</td><td>media · smb://192.168.1.20</td><td class="err">环境为空</td></tr>' +
        '<tr><td class="num">10</td><td>dup_backup · 对象存储控制台 / 生产</td><td class="muted">用户名重复，按「跳过」处理</td></tr>' +
      '</tbody></table></div>' +
      '<div class="btn-row"><button class="btn" data-act="import-export-errors">导出错误行 CSV</button>' +
        '<span class="left"></span><button class="btn btn-primary" data-act="go" data-route="/vault">查看导入结果</button></div>' +
    '</div>';
  }

  var body = '<div class="appbody">' +
    '<div class="page-hd"><div class="ph-row">' +
      '<button class="icon-btn" data-act="go" data-route="/vault" aria-label="返回">' + icon('arrow-left') + '</button>' +
      '<div><h1>从 CSV 导入</h1><div class="ph-sub">批量迁移旧笔记或表格中的账号</div></div>' +
      '<div class="ph-actions"><span class="chip">' + icon('shield') + '本地处理 · 无明文临时文件</span></div>' +
    '</div></div>' +
    '<div class="page-body"><div class="wrap">' + stepbar + content + '</div></div>' +
  '</div>';
  return appFrame(body);
}

/* ================= P-13 修改主密码 ================= */
function viewPassword(p) {
  var state = p.get('state') || '';
  var body;

  if (state === 'progress') {
    body = '<div class="page-body"><div class="wrap">' +
      '<div class="panel">' +
        '<div class="panel-title">正在重新加密密码库</div>' +
        '<div class="panel-sub">旧主密码已验证。正在用新密钥重写全部条目，完成后原子替换库文件。</div>' +
        '<div class="progress-row" style="margin-top:12px"><span class="spinner"></span><span class="grow">重加密 22 个账号…</span><span class="pct" id="rekeyPct">0%</span></div>' +
        '<div class="progress" style="margin-top:10px"><i id="rekeyBar" style="width:4%"></i></div>' +
        '<div style="margin-top:16px;display:flex;flex-direction:column;gap:8px">' +
          '<div class="pw-rule is-ok">' + icon('check-circle') + '旧主密码验证通过</div>' +
          '<div class="pw-rule is-ok">' + icon('check-circle') + '新密钥已派生</div>' +
          '<div class="pw-rule">' + icon('clock') + '重写条目并校验密文…</div>' +
          '<div class="pw-rule">' + icon('clock') + '原子替换库文件并保留回滚点</div>' +
        '</div>' +
        '<div class="notice notice-warn" style="margin-top:14px">' + icon('alert') +
          '<div>此过程不要关闭应用或断开电源。若中断，库会回滚到修改前状态，旧主密码继续有效。</div></div>' +
      '</div>' +
    '</div></div>';
    return appFrame('<div class="appbody"><div class="page">' + pageHeader('修改主密码', '正在重加密') + body + '</div></div>');
  }

  if (state === 'fail') {
    body = '<div class="page-body"><div class="wrap">' +
      '<div class="notice notice-danger" style="margin-bottom:12px">' + icon('alert') +
        '<div><b>修改失败：重加密过程中写入失败。</b><br>系统返回：磁盘空间不足（0x80070070）。静匣已回滚到修改前的库文件，<b>旧主密码仍然有效</b>，数据未丢失。</div></div>' +
      '<div class="panel">' +
        '<div class="panel-title">建议处理</div>' +
        '<div class="set-desc">清理库所在磁盘的空间（至少保留 2 倍库大小的可用空间），然后重试。</div>' +
        '<div class="kvline"><span class="k">库大小</span><span class="v">412 KB</span></div>' +
        '<div class="kvline"><span class="k">当前状态</span><span class="v">已回滚 · 未产生半加密库</span></div>' +
        '<div class="btn-row"><button class="btn btn-primary" data-act="go" data-route="/password">重新尝试</button>' +
          '<button class="btn" data-act="go" data-route="/settings?tab=security">返回设置</button></div>' +
      '</div>' +
    '</div></div>';
    return appFrame('<div class="appbody"><div class="page">' + pageHeader('修改主密码', '失败并已回滚') + body + '</div></div>');
  }

  var wrong = state === 'wrong';
  var weak = state === 'weak';
  var oldVal = wrong ? 'StillVault-2025' : '';
  var newVal = weak ? 'stillvault' : '';

  body = '<div class="page-body"><div class="wrap">' +
    '<div class="panel">' +
      '<div class="field"><label class="label" for="oldPw">当前主密码 <span class="req">*</span></label>' +
        '<div class="input-affix"><input class="input' + (wrong ? ' is-error' : '') + '" id="oldPw" type="password" value="' + esc(oldVal) + '" autocomplete="current-password" data-autofocus>' +
          '<button class="icon-btn" data-act="toggle-input-pw" data-target="oldPw" aria-label="显示密码">' + icon('eye') + '</button></div>' +
        (wrong ? '<div class="field-error is-on">' + icon('alert') + '<span>当前主密码不正确。修改失败，库文件未发生任何变化。</span></div>' : '') +
      '</div>' +
      '<div class="field"><label class="label" for="newPw">新主密码 <span class="req">*</span></label>' +
        '<div class="input-affix"><input class="input' + (weak ? ' is-error' : '') + '" id="newPw" type="password" value="' + esc(newVal) + '" autocomplete="new-password">' +
          '<button class="icon-btn" data-act="toggle-input-pw" data-target="newPw" aria-label="显示密码">' + icon('eye') + '</button></div>' +
        (weak ? '<div class="field-error is-on">' + icon('alert') + '<span>新主密码强度不足：至少 12 个字符，并混合大小写字母、数字或符号。</span></div>' : '') +
        '<div style="margin-top:8px">' + strengthMeter(newVal, 'pwStrength') + '</div>' +
        '<div class="field-help">建议 16 位以上。修改后旧主密码立即失效，请一并更新你保管它的位置。</div>' +
      '</div>' +
      '<div class="field"><label class="label" for="newPw2">确认新主密码 <span class="req">*</span></label>' +
        '<input class="input" id="newPw2" type="password" value="' + esc(newVal) + '" autocomplete="new-password">' +
      '</div>' +
      '<div class="notice notice-info">' + icon('info') +
        '<div>使用「单独口令」导出的加密备份不受主密码变更影响；使用旧主密码保护的备份仍需旧主密码打开。</div></div>' +
      '<div class="notice notice-warn" style="margin-top:10px">' + icon('alert') +
        '<div><b>忘记新主密码同样无法恢复。</b>修改前请确认新主密码已妥善记录。</div></div>' +
      '<div class="btn-row"><button class="btn" data-act="go" data-route="/settings?tab=security">取消</button>' +
        '<span class="left"></span><button class="btn btn-primary" data-act="rekey-start">开始重加密</button></div>' +
    '</div>' +
  '</div></div>';

  return appFrame('<div class="appbody"><div class="page">' + pageHeader('修改主密码', '需要验证当前主密码') + body + '</div></div>');
}

function pageHeader(title, sub) {
  return '<div class="page-hd"><div class="ph-row">' +
    '<button class="icon-btn" data-act="go" data-route="/settings?tab=security" aria-label="返回">' + icon('arrow-left') + '</button>' +
    '<div><h1>' + title + '</h1><div class="ph-sub">' + sub + '</div></div>' +
  '</div></div>';
}
