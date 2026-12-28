#!/usr/bin/env bash
# =============================================================================
# 静匣 StillVault · v1.0.6 发布脚本
#
# 设计约束（务必保持）：
# 1. 只读取环境变量 GH_TOKEN，**不写入任何文件、不打印、不进入 argv**（curl 用 -K 从管道读配置）；
# 2. `--dry-run` 完整走一遍本地校验与「将要执行的命令」，但**不联系 GitHub、不改 git 状态**；
# 3. 上传前必须本地核验：SHA256 清单逐项校验 + PE 结构断言（GUI 子系统 / 7 个图标 / 无 CRT DLL）
#    + 安装包 ProductVersion；任何一项不通过立即中止，绝不上传未核验产物；
# 4. 默认上传 release/ 下已核验的本地产物；`--ci-wait=秒` 时若 CI（windows.yml）在窗口内成功，
#    则下载其产物、重算 SHA256 并**重新核验**后才替换。
#
# 用法：
#   GH_TOKEN=*** ./publish.sh --dry-run          # 演练（推荐先跑）
#   GH_TOKEN=*** ./publish.sh                    # 真实发布
#   GH_TOKEN=*** ./publish.sh --ci-wait=900      # 等 CI 成功并改用 CI 产物
#
# 环境变量：
#   GH_TOKEN               必填（真实发布时）；dry-run 可缺省
#   STILLVAULT_REPO        仓库工作区，默认 /workspace/still-vault-ggb9xmdp
#   STILLVAULT_RELEASE_DIR 产物目录，默认脚本所在目录
# =============================================================================
set -euo pipefail

VERSION="1.0.6"
TAG="v${VERSION}"
BASE_COMMIT="b8648b4"                       # 线上 v1.0.5 / main 的提交
SOURCE_BRANCH="trae/agent-74e75b23e9301ec2" # 本次补丁分支
REPO_SLUG="DlaoAyu/still-vault"
API="https://api.github.com"
CI_ARTIFACT="StillVault-windows-x64"

REPO_DIR="${STILLVAULT_REPO:-/workspace/still-vault-ggb9xmdp}"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
RELEASE_DIR="${STILLVAULT_RELEASE_DIR:-$SCRIPT_DIR}"

EXE="stillvault.exe"
PORTABLE="StillVault-${VERSION}-x64-portable.zip"
SETUP="StillVault-Setup-${VERSION}-x64.exe"
DOCS="StillVault-${VERSION}-docs.zip"
SUMS="SHA256SUMS-Windows.txt"
NOTES="RELEASE-NOTES-${TAG}.md"
ASSETS=("$EXE" "$PORTABLE" "$SETUP" "$DOCS")

DRY_RUN=false
CI_WAIT_SECS=0

log()  { printf '\033[1;34m==>\033[0m %s\n' "$*"; }
warn() { printf '\033[1;33m[警告]\033[0m %s\n' "$*" >&2; }
die()  { printf '\033[1;31m[失败]\033[0m %s\n' "$*" >&2; exit 1; }

usage() { sed -n '2,28p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'; exit 0; }

parse_args() {
  for arg in "$@"; do
    case "$arg" in
      --dry-run)   DRY_RUN=true ;;
      --ci-wait=*) CI_WAIT_SECS="${arg#*=}" ;;
      -h|--help)   usage ;;
      *)           die "未知参数：$arg（用 --help 查看用法）" ;;
    esac
  done
  [[ "$CI_WAIT_SECS" =~ ^[0-9]+$ ]] || die "--ci-wait 需要整数秒：$CI_WAIT_SECS"
}

# 打印（dry-run）或执行（真实）。token 永不经过这里。
run() {
  if $DRY_RUN; then
    printf '  [dry-run] %s\n' "$*"
  else
    "$@"
  fi
}

# GitHub API：token 经 -K 从管道注入，不出现在 argv / 文件 / 日志。
api() { # api METHOD PATH [curl args...]
  local method="$1" path="$2"
  shift 2
  [[ -n "${GH_TOKEN:-}" ]] || die "缺少 GH_TOKEN 环境变量"
  printf 'header = "Authorization: token %s"\nheader = "Accept: application/vnd.github+json"\n' \
    "$GH_TOKEN" | curl -sS -K - -X "$method" "$@" "${API}${path}"
}

# -----------------------------------------------------------------------------
# 1. 前置检查
# -----------------------------------------------------------------------------
require_tools() {
  local t
  for t in git sha256sum curl python3; do
    command -v "$t" >/dev/null 2>&1 || die "缺少命令：$t"
  done
  [[ -d "$REPO_DIR/.git" ]] || die "不是 git 工作区：$REPO_DIR"
  [[ -d "$RELEASE_DIR" ]] || die "产物目录不存在：$RELEASE_DIR"
}

check_git_state() {
  git -C "$REPO_DIR" rev-parse --verify -q HEAD >/dev/null || die "仓库没有提交"
  local branch head local_main origin_main
  branch="$(git -C "$REPO_DIR" rev-parse --abbrev-ref HEAD)"
  head="$(git -C "$REPO_DIR" rev-parse HEAD)"
  log "仓库 HEAD：$head（分支 $branch）"

  [[ "$branch" == "$SOURCE_BRANCH" ]] || die "必须在 $SOURCE_BRANCH 上发布，当前是 $branch"
  [[ -z "$(git -C "$REPO_DIR" status --porcelain)" ]] || die "工作区不干净，请先提交或丢弃改动"
  git -C "$REPO_DIR" merge-base --is-ancestor "$BASE_COMMIT" HEAD \
    || die "HEAD 未包含基线 $BASE_COMMIT，拒绝发布"
  if git -C "$REPO_DIR" rev-parse -q --verify "refs/tags/$TAG" >/dev/null; then
    die "本地已存在 tag $TAG（重复发布请先人工确认）"
  fi

  if $DRY_RUN; then
    local_main="$(git -C "$REPO_DIR" rev-parse --verify -q refs/heads/main || true)"
    if [[ -z "$local_main" ]]; then
      warn "dry-run：本地无 main 引用，跳过 main==$BASE_COMMIT 校验"
    elif [[ "$local_main" == "$BASE_COMMIT"* ]]; then
      log "本地 main == $BASE_COMMIT（与线上 v1.0.5 一致）"
    else
      warn "dry-run：本地 main=$local_main 不是 $BASE_COMMIT（真实发布会先 fetch 再强制校验）"
    fi
    warn "dry-run：跳过 git fetch 与远端 tag 查询（不联系 GitHub）"
  else
    log "拉取远端 main 校验基线"
    git -C "$REPO_DIR" fetch --quiet origin main
    origin_main="$(git -C "$REPO_DIR" rev-parse origin/main)"
    [[ "$origin_main" == "$BASE_COMMIT"* ]] \
      || die "远端 main=$origin_main ≠ 预期 $BASE_COMMIT，可能被他人推进，人工确认后再发"
    if git -C "$REPO_DIR" ls-remote --exit-code --tags origin "refs/tags/$TAG" >/dev/null 2>&1; then
      die "远端已存在 tag $TAG"
    fi
    log "远端 main == $BASE_COMMIT，tag $TAG 尚不存在"
  fi
}

# -----------------------------------------------------------------------------
# 2. 产物核验（存在性 → SHA256 清单 → PE 结构 → 安装包版本）
# -----------------------------------------------------------------------------
verify_assets() {
  local a
  log "校验产物存在且非空"
  for a in "${ASSETS[@]}"; do
    [[ -s "$RELEASE_DIR/$a" ]] || die "缺少产物或为空：$RELEASE_DIR/$a"
  done
  [[ -s "$RELEASE_DIR/$NOTES" ]] || die "缺少发布说明：$RELEASE_DIR/$NOTES"
  [[ -s "$RELEASE_DIR/$SUMS" ]]  || die "缺少校验清单：$RELEASE_DIR/$SUMS"

  log "按 $SUMS 逐项校验 SHA256"
  ( cd "$RELEASE_DIR" && sha256sum -c "$SUMS" ) || die "SHA256 校验失败：产物与清单不一致"

  log "PE 结构断言（GUI 子系统 / 7 个图标尺寸 / 无 CRT DLL）"
  python3 - "$RELEASE_DIR/$EXE" "$REPO_DIR/assets/stillvault.ico" <<'PY' || die "PE 结构断言失败"
import struct, sys
exe, ico_path = sys.argv[1], sys.argv[2]
d = open(exe, 'rb').read()
assert d[:2] == b'MZ', '不是 PE 文件'
pe = struct.unpack_from('<I', d, 0x3c)[0]
assert d[pe:pe + 4] == b'PE\0\0', 'PE 头无效'
nsec = struct.unpack_from('<H', d, pe + 6)[0]
optsz = struct.unpack_from('<H', d, pe + 20)[0]
assert struct.unpack_from('<H', d, pe + 24)[0] == 0x20b, '不是 PE32+'
subsystem = struct.unpack_from('<H', d, pe + 24 + 68)[0]
assert subsystem == 2, f'subsystem={subsystem}，应为 2（GUI 子系统）'
secs, base = [], pe + 24 + optsz
for i in range(nsec):
    o = base + i * 40
    name = d[o:o + 8].rstrip(b'\0').decode('latin1')
    vsz, va, rsz, rp = struct.unpack_from('<IIII', d, o + 8)
    secs.append((name, va, vsz, rp, rsz))
def r2o(rva):
    for _, va, vsz, rp, rsz in secs:
        if va <= rva < va + max(vsz, rsz):
            return rp + (rva - va)
    return None
off, dlls = r2o(struct.unpack_from('<I', d, pe + 24 + 112 + 8)[0]), []
while True:
    _, _, _, name_rva, _ = struct.unpack_from('<IIIII', d, off)
    if name_rva == 0:
        break
    o2 = r2o(name_rva)
    dlls.append(d[o2:d.index(b'\0', o2)].decode().lower())
    off += 20
bad = [x for x in dlls
       if x in ('vcruntime140.dll', 'vcruntime140_1.dll', 'msvcp140.dll')
       or x.startswith('api-ms-win-crt')]
assert not bad, f'仍依赖 CRT DLL：{bad}'
rsrc = next(s for s in secs if s[0] == '.rsrc')
blob = d[rsrc[3]:rsrc[3] + rsrc[4]]
ico = open(ico_path, 'rb').read()
cnt = struct.unpack_from('<H', ico, 4)[0]
hit = 0
for i in range(cnt):
    e = 6 + i * 16
    size, off2 = struct.unpack_from('<II', ico, e + 8)
    img = ico[off2:off2 + size]
    hit += img[:min(64, len(img))] in blob
assert cnt == 7 and hit == 7, f'图标尺寸 {hit}/{cnt}，应为 7/7'
print(f'  exe {len(d):,} B  subsystem=2  imports={len(dlls)}（无 CRT）  icons=7/7')
PY

  log "安装包版本号断言（ProductVersion == $VERSION.0）"
  python3 - "$RELEASE_DIR/$SETUP" "$VERSION" <<'PY' || die "安装包版本号不正确"
import struct, sys
setup, want = sys.argv[1], sys.argv[2]
d = open(setup, 'rb').read()
i = d.find(struct.pack('<I', 0xFEEF04BD))
assert i > 0, '未找到 VS_FIXEDFILEINFO'
pms, pls = struct.unpack_from('<II', d, i + 16)
ver = '%d.%d.%d' % (pms >> 16, pms & 0xFFFF, pls >> 16)
assert ver == want and (pls & 0xFFFF) == 0, f'ProductVersion={ver}.{pls & 0xFFFF}，应为 {want}.0'
print(f'  setup {len(d):,} B  ProductVersion={ver}.0')
PY
}

# -----------------------------------------------------------------------------
# 3. 可选：等待 CI 并替换产物（必须重算 SHA256 并重新核验）
# -----------------------------------------------------------------------------
ci_refresh() {
  [[ "$CI_WAIT_SECS" -gt 0 ]] || return 0
  log "等待 CI（windows.yml）成功，超时 ${CI_WAIT_SECS}s"
  if $DRY_RUN; then
    printf '  [dry-run] 轮询 /repos/%s/actions/workflows/windows.yml/runs?branch=main（最多 %ss）\n' \
      "$REPO_SLUG" "$CI_WAIT_SECS"
    printf '  [dry-run] 成功后下载 artifact %s → 解出 3 个 Windows 产物 → 重算 %s → 重新核验\n' \
      "$CI_ARTIFACT" "$SUMS"
    return 0
  fi
  local deadline run_id=""
  deadline=$(( $(date +%s) + CI_WAIT_SECS ))
  while (( $(date +%s) < deadline )); do
    run_id="$(api GET "/repos/${REPO_SLUG}/actions/workflows/windows.yml/runs?branch=main&per_page=1" \
      | python3 -c 'import json,sys
d=json.load(sys.stdin)
runs=d.get("workflow_runs") or [{}]
r=runs[0]
print(r.get("id","") if r.get("conclusion")=="success" else "")')"
    [[ -n "$run_id" ]] && break
    sleep 30
  done
  if [[ -z "$run_id" ]]; then
    warn "CI 未在 ${CI_WAIT_SECS}s 内成功，继续使用 release/ 下已核验的本地产物"
    return 0
  fi
  log "CI run $run_id 成功，下载 artifact $CI_ARTIFACT"
  local tmp url
  tmp="$(mktemp -d)"
  api GET "/repos/${REPO_SLUG}/actions/runs/${run_id}/artifacts" > "$tmp/list.json"
  url="$(python3 - "$tmp/list.json" "$CI_ARTIFACT" <<'PY'
import json, sys
data = json.load(open(sys.argv[1], encoding='utf-8'))
print(next(a['archive_download_url'] for a in data['artifacts'] if a['name'] == sys.argv[2]))
PY
)"
  [[ -n "$url" ]] || die "CI 产物中找不到 $CI_ARTIFACT"
  printf 'header = "Authorization: token %s"\n' "$GH_TOKEN" | curl -sSL -K - -o "$tmp/ci.zip" "$url"
  python3 - "$tmp/ci.zip" "$RELEASE_DIR" <<'PY'
import os, shutil, sys, zipfile
z, out = zipfile.ZipFile(sys.argv[1]), sys.argv[2]
for n in z.namelist():
    base = os.path.basename(n)
    if base == 'stillvault.exe' or (base.endswith('.exe') and base.startswith('StillVault-Setup')) \
            or (base.endswith('.zip') and base.startswith('StillVault-') and 'docs' not in base):
        with z.open(n) as f, open(os.path.join(out, base), 'wb') as g:
            shutil.copyfileobj(f, g)
        print('  替换为 CI 产物：', base)
PY
  rm -rf "$tmp"
  log "重算 $SUMS（Windows 三件套 + 文档包）"
  ( cd "$RELEASE_DIR" && sha256sum "${ASSETS[@]}" > "$SUMS" )
  log "对 CI 产物重新核验"
  verify_assets
}

# -----------------------------------------------------------------------------
# 4. 发布
# -----------------------------------------------------------------------------
release_json() {
  python3 - "$TAG" "$1" <<'PY'
import json, sys
tag, notes = sys.argv[1], sys.argv[2]
body = open(notes, encoding='utf-8').read()
print(json.dumps({"tag_name": tag, "name": f"静匣 StillVault {tag[1:]}",
                  "body": body, "draft": False, "prerelease": False}, ensure_ascii=False))
PY
}

do_publish() {
  local head json resp upload a ct
  head="$(git -C "$REPO_DIR" rev-parse HEAD)"

  log "步骤 1/4：推送 $SOURCE_BRANCH → main（fast-forward，不加 force）"
  run git -C "$REPO_DIR" push origin "HEAD:main"

  log "步骤 2/4：打 annotated tag $TAG 并推送"
  run git -C "$REPO_DIR" tag -a "$TAG" -m "静匣 StillVault $TAG" \
    -m "1.0.6 补丁：列宽重排 / 复制按钮贴合 / 复制为新账号 / 环境折叠"
  run git -C "$REPO_DIR" push origin "refs/tags/$TAG"

  log "步骤 3/4：创建 GitHub Release（$TAG @ $head）"
  json="$(release_json "$RELEASE_DIR/$NOTES")"
  if $DRY_RUN; then
    printf '  [dry-run] curl -X POST %s/repos/%s/releases --data-binary <发布说明 JSON，%s 字节，来自 %s>\n' \
      "$API" "$REPO_SLUG" "${#json}" "$NOTES"
  else
    resp="$(api POST "/repos/${REPO_SLUG}/releases" \
      -H "Content-Type: application/json" --data-binary "$json")"
    upload="$(printf '%s' "$resp" | python3 -c 'import json,sys
print(json.load(sys.stdin)["upload_url"].split("{")[0])')"
    [[ -n "$upload" ]] || die "创建 Release 失败：$resp"
    log "Release 已创建，开始上传"
  fi

  log "步骤 4/4：上传 ${#ASSETS[@]} 个资产"
  for a in "${ASSETS[@]}"; do
    case "$a" in
      *.zip) ct="application/zip" ;;
      *)     ct="application/octet-stream" ;;
    esac
    if $DRY_RUN; then
      printf '  [dry-run] curl -X POST https://uploads.github.com/repos/%s/releases/<id>/assets?name=%s -H "Content-Type: %s" --data-binary @%s/%s\n' \
        "$REPO_SLUG" "$a" "$ct" "$RELEASE_DIR" "$a"
    else
      printf 'header = "Authorization: token %s"\n' "$GH_TOKEN" \
        | curl -sS -K - -X POST -H "Content-Type: $ct" \
            --data-binary "@${RELEASE_DIR}/${a}" "${upload}?name=${a}" >/dev/null
      log "  已上传 $a"
    fi
  done

  log "完成：https://github.com/${REPO_SLUG}/releases/tag/${TAG}"
}

main() {
  parse_args "$@"
  require_tools
  log "版本 $VERSION · tag $TAG · 分支 $SOURCE_BRANCH · 产物目录 $RELEASE_DIR"
  if $DRY_RUN; then
    log "模式：dry-run（不联系 GitHub、不改 git 状态、不打印 token）"
  elif [[ -z "${GH_TOKEN:-}" ]]; then
    die "真实发布需要 GH_TOKEN 环境变量"
  fi
  check_git_state
  verify_assets
  ci_refresh
  do_publish
}

main "$@"
