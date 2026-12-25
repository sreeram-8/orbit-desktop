# Orbit Desktop · 0.3.0

Orbit Files is a native Rust file manager inspired by the layout of [RustyFiles](https://github.com/gelenmedya/rustyfiles). This version uses Orbit's own UI and file operations. It does not bundle or start RustyFiles.

## Open Files

Download an artifact from the [latest successful Windows build](https://github.com/sreeram-8/orbit-desktop/actions/workflows/windows.yml). These are unsigned previews. The hosted build compiles the app without testing the desktop UI.

- **Portable** — double-click `Orbit-Files.exe` to open the file manager directly. This is a copy of the suite executable that selects Files by filename. Keep the name unchanged. The regular `orbit-desktop.exe` opens the dock.
- **Setup** — adds Orbit Files, Dock and Tasks to the Start menu for your Windows account. Close older Orbit windows before upgrading. Remove from Settings → Apps → Installed apps. Orbit does not replace Explorer, change file associations or start at login.

## Working in Files

Home shows your personal folders and drive capacity. Click a breadcrumb to navigate or press Ctrl+L to type an absolute folder path. Ctrl+F filters names in the current folder. Click a column to sort and click again to reverse. Double-click a row to open. Ctrl and Shift support multiple selection. Right-click for actions.

| Shortcut | Action |
| --- | --- |
| Ctrl+T / Ctrl+W | New tab / close tab |
| Middle-click a folder | Open in another tab |
| Alt+Left / Right / Up | Back / forward / parent |
| F6 | Split or return to a single pane |
| Space | Toggle the single-pane preview |
| Ctrl+A | Select all visible rows |
| Ctrl+C / X / V | Copy / cut / paste within Orbit Files |
| Ctrl+Shift+N / F2 / Delete | Create folder / rename / request recycling |
| F5 | Rescan the folder |

To copy between folders, press F6, click the destination pane and navigate to a folder. Select items in the source pane and choose **Copy across**. Windows handles the transfer. Duplicate names request automatic renaming. If interrupted, check both folders. Copy and cut use an internal list for this Orbit window. Copy path puts text on the Windows clipboard.

Preview supports common images, a 16 KB excerpt of supported text files, and a count of direct folder entries. Large or unsupported files show details only. Changes from other apps may need F5. Use disposable files for first trials. File operations affect real data.

## Other modes

Launch `orbit-desktop.exe` for the floating dock or add `tasks` for the process monitor. The dock's rightmost × closes it. Tasks can terminate processes after confirmation, which can lose unsaved work.

## Building

The GitHub-hosted Windows workflow compiles x64 release mode with Cargo and packages the results with Inno Setup. The app uses egui, sysinfo and Windows APIs. The file browser is in [src/files.rs](src/files.rs), with storage and rendering helpers in [src/files](src/files).
