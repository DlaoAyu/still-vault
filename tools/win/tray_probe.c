// 1.0.5 托盘交互探针（Wine / Windows 冒烟用）。
//
// 在静匣的托盘消息窗口上投递与真实鼠标点击、菜单选择**完全相同**的消息，
// 用来在没有真实鼠标的环境里验证托盘代码路径：
//   左键 / 双击 → WM_APP+1 + lParam=WM_LBUTTONUP / WM_LBUTTONDBLCLK
//   菜单        → WM_COMMAND + wParam=菜单项 ID（1=显示主窗口，2=退出静匣）
//
// 编译：x86_64-w64-mingw32-gcc -O2 -o tray_probe.exe tray_probe.c -luser32
// 用法：tray_probe.exe <left|double|right|menu-show|menu-quit|find>
// 退出码：0 投递成功；2 未找到托盘窗口（托盘未创建）；3 投递失败。

#include <stdio.h>
#include <string.h>
#include <windows.h>

#define TRAY_CLASS L"StillVaultTrayWnd"
#define MAIN_TITLE L"静匣 StillVault"
#define TRAY_MSG (WM_APP + 1)

static BOOL CALLBACK list_cb(HWND w, LPARAM lp) {
    (void)lp;
    DWORD pid = 0;
    char cls[128] = {0};
    char title[256] = {0};
    wchar_t wt[256] = {0};
    GetWindowThreadProcessId(w, &pid);
    GetClassNameA(w, cls, sizeof(cls));
    GetWindowTextW(w, wt, 256);
    WideCharToMultiByte(CP_UTF8, 0, wt, -1, title, sizeof(title), NULL, NULL);
    printf("hwnd=%p pid=%lu visible=%d class=%s title=%s\n", (void *)w, (unsigned long)pid,
           IsWindowVisible(w), cls, title);
    return TRUE;
}

int main(int argc, char **argv) {
    if (argc < 2) {
        printf("usage: tray_probe <left|double|right|menu-show|menu-quit|find|list|show|visible|close|clip>\n");
        return 1;
    }
    const char *cmd = argv[1];

    if (strcmp(cmd, "list") == 0) {
        EnumWindows(list_cb, 0);
        return 0;
    }
    if (strcmp(cmd, "show") == 0) {
        // 诊断用：只按标题找主窗口并显示，验证 Win32 层能否恢复窗口。
        HWND m = FindWindowW(NULL, MAIN_TITLE);
        printf("main hwnd=%p\n", (void *)m);
        if (m == NULL) return 2;
        ShowWindow(m, SW_RESTORE);
        ShowWindow(m, SW_SHOW);
        BringWindowToTop(m);
        SetForegroundWindow(m);
        Sleep(500);
        printf("visible after show=%d\n", IsWindowVisible(m));
        return IsWindowVisible(m) ? 0 : 4;
    }
    if (strcmp(cmd, "clip") == 0) {
        // 读取 Windows 剪贴板文本，用于验证「到期自动清除」是否真的发生。
        if (!OpenClipboard(NULL)) {
            printf("CLIP_BUSY\n");
            return 5;
        }
        HANDLE h = GetClipboardData(CF_UNICODETEXT);
        if (h == NULL) {
            CloseClipboard();
            printf("CLIP_EMPTY\n");
            return 0;
        }
        char buf[1024] = {0};
        wchar_t *p = (wchar_t *)GlobalLock(h);
        if (p != NULL) {
            WideCharToMultiByte(CP_UTF8, 0, p, -1, buf, sizeof(buf), NULL, NULL);
            GlobalUnlock(h);
        }
        CloseClipboard();
        printf("CLIP:%s\n", buf);
        return 0;
    }
    if (strcmp(cmd, "visible") == 0) {
        HWND m = FindWindowW(NULL, MAIN_TITLE);
        if (m == NULL) { printf("MAIN_NOT_FOUND\n"); return 2; }
        printf("visible=%d\n", IsWindowVisible(m));
        return IsWindowVisible(m) ? 0 : 4;
    }
    if (strcmp(cmd, "close") == 0) {
        // 与用户点关闭按钮 / Alt+F4 等价的 WM_CLOSE，触发应用的关闭策略。
        HWND m = FindWindowW(NULL, MAIN_TITLE);
        if (m == NULL) { printf("MAIN_NOT_FOUND\n"); return 2; }
        BOOL okc = PostMessageW(m, WM_CLOSE, 0, 0);
        printf("post close -> %s\n", okc ? "ok" : "fail");
        return okc ? 0 : 3;
    }

    HWND w = FindWindowW(TRAY_CLASS, NULL);
    if (w == NULL) {
        printf("TRAY_WINDOW_NOT_FOUND\n");
        return 2;
    }
    printf("tray hwnd=%p\n", (void *)w);

    BOOL ok = FALSE;
    if (strcmp(cmd, "left") == 0) {
        ok = PostMessageW(w, TRAY_MSG, 0, WM_LBUTTONUP);
    } else if (strcmp(cmd, "double") == 0) {
        ok = PostMessageW(w, TRAY_MSG, 0, WM_LBUTTONDBLCLK);
    } else if (strcmp(cmd, "right") == 0) {
        ok = PostMessageW(w, TRAY_MSG, 0, WM_RBUTTONUP);
    } else if (strcmp(cmd, "menu-show") == 0) {
        ok = PostMessageW(w, WM_COMMAND, 1, 0);
    } else if (strcmp(cmd, "menu-quit") == 0) {
        ok = PostMessageW(w, WM_COMMAND, 2, 0);
    } else if (strcmp(cmd, "find") == 0) {
        ok = TRUE;
    } else {
        printf("unknown command: %s\n", cmd);
        return 1;
    }
    printf("post %s -> %s\n", cmd, ok ? "ok" : "fail");
    return ok ? 0 : 3;
}
