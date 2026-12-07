# Platform behaviour (macOS and Windows)

| Capability | macOS | Windows | Fallback / note |
|---|---|---|---|
| Webview | WKWebView | WebView2 (installer bootstraps it if missing) | Build targets Safari 14 / Chrome 105 |
| Tray | Menu bar icon; left click opens the menu; minutes shown as a title next to the icon while a timer runs | Notification-area icon; left click opens the window, right click the menu | If the tray can't be created the app still works and closing the window quits instead of hiding |
| Close window | Hides to the menu bar (setting); Dock click reopens | Hides to the tray (setting) | `closeToTray` off = close quits |
| Notifications | Notification Center; the first notification may prompt for permission; unbundled `tauri dev` builds may show as a different app or not at all | Toast notifications; the installed app registers its AppUserModelID | Denied permission = reminders are logged and skipped, the app keeps working |
| Background | Reminders run while the process runs (window open or hidden). Quit stops everything | Same | "Launch at login" (LaunchAgent on macOS, Run registry key on Windows) |
| Secrets | Keychain | Credential Manager | `keyring` crate |
| Single instance | Second launch focuses the running app | Same | `tauri-plugin-single-instance`, registered first |
| Shortcuts | ⌘1-⌘8 sections, ⌘↵ submits the complete dialog | Ctrl+1-8, Ctrl+Enter | Shown with the right modifier per OS |
| Theme | Follows system light/dark live | Same | Manual override in Settings |
| Data folder | `~/Library/Application Support/dev.momentum.desktop/` | `%APPDATA%\dev.momentum.desktop\` | Logs in `logs/momentum.log` |
| Installer | `.app` + `.dmg` | NSIS `.exe` (per-user) + `.msi` | Unsigned locally; see README for signing |

## Verified where

See README "Verification status". macOS: built and launched from this machine. Windows: only via the
CI workflow (`.github/workflows/ci.yml`, `windows-latest`) — it has not been run on a Windows machine
from this session, so treat Windows as not yet validated until that job (and a manual install check)
has passed.
