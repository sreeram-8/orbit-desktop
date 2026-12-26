# Orbit Desktop · 0.3.3

Orbit Files is an independent Rust file manager based on the 0.3.0 code. It uses Windows shell icons and an Explorer-style dark layout. It does not build, bundle or launch RustyFiles. Earlier 0.4.0 builds used RustyFiles and remain separate in Git history.

## Open Files

Download an artifact from the [latest successful Windows build](https://github.com/sreeram-8/orbit-desktop/actions/workflows/windows.yml). These are unsigned previews. The hosted build compiles the app without testing the desktop UI.

- **Portable** — extract the entire folder. There is one executable, `orbit-desktop.exe`. It opens the dock by default. The small `Orbit-Files.cmd` and `Orbit-Tasks.cmd` launchers open the same program with the argument `files` or `tasks`. You can also open Files from the yellow folder button on the dock.
- **Setup** — adds Orbit Files, Dock and Tasks to the Start menu for your Windows account. Close older Orbit windows before upgrading. Remove from Settings → Apps → Installed apps. Orbit does not replace Explorer, change file associations or start at login.

## Appearance and performance

The gear or Ctrl+, opens Files settings. Liquid glass requests the desktop acrylic effect on supported Windows 11 systems, with a solid fallback and an adjustable tint. The result depends on Windows transparency preferences, graphics drivers and desktop composition. Settings can also reopen up to 24 tabs and a split view, show the preview panel, and enable thumbnails. Preferences live in %LOCALAPPDATA%\Orbit Desktop\files-settings.json. With multiple windows, the last one to save a change wins.

Right-click an item to choose an ICO, PNG, JPEG, WebP or BMP. You can apply an icon to a single absolute path or a file extension. Choose a local image and keep it in place. Files stores the path only. A moved or renamed item needs a new assignment. Reset individual assignments in Settings. These are Orbit-only changes.

Use View → Photos or Grid for image thumbnails. Loading is limited to two jobs at a time and 256 cached images. Unsupported or oversized images use the Windows type icon. F5 clears the thumbnail cache. Sorting runs on workers and the filtered row list is reused between redraws. The hosted Windows tests compare the previous and current filtering algorithms on synthetic data, not end-to-end speed or competitor performance.

## Working in Files

Home shows personal folders, Quick access pins and drive capacity. Right-click a folder to pin it. Pins persist in %LOCALAPPDATA%\Orbit Desktop\pins.txt. Quick access uses Windows folder icons and supports right-click icon overrides. View offers Details, List, Cards, Grid, Photos and compact Columns with five sizes. Adaptive layout uses List in narrow panes. Shelf shows the current Orbit copy or cut selection. Click a breadcrumb to navigate or press Ctrl+L to type an absolute folder path. Click a column to sort and click again to reverse. Double-click to open. Ctrl and Shift support multiple selection.

Ctrl+F filters this folder as you type. Press Enter to search subfolders by name, or click the magnifier. Combine words in any order with `ext:jpg,png`, `*.pdf`, `kind:folder`, `kind:file` or exclusions like `-draft`. Editing a recursive query restarts it after a short pause. Stop cancels the scan. Right-click a match to open its location in another tab. Recursive search stops at 10,000 matches. Recursive searches and folder-size scans skip inaccessible entries and reparse points, including junctions and some cloud files. Reported sizes sum file lengths rather than space allocated on disk.

| Shortcut | Action |
| --- | --- |
| Ctrl+T / Ctrl+W | New tab / close tab |
| Ctrl+N | New Files window at this location |
| Ctrl+Shift+T / Ctrl+Tab | Reopen a closed location / cycle tabs |
| Middle-click a folder | Open in another tab |
| Alt+Left / Right / Up | Back / forward / parent |
| F6 | Split or return to a single pane |
| Space | Toggle the single-pane preview |
| Ctrl+A | Select all visible rows |
| Ctrl+C / X / V | Copy / cut / paste within Orbit Files |
| Ctrl+Shift+N / F2 / Delete | Create folder / rename / request recycling |
| F5 | Rescan the folder |

To copy between folders, press F6, click the destination pane and navigate to a folder. Select items in the source pane and choose **Copy across**. Windows handles the transfer. Duplicate names request automatic renaming. If interrupted, check both folders. Copy and cut use an internal list for this Orbit window. Copy path puts text on the Windows clipboard.

In Split view, the comparison button next to Copy across selects visible entries with names missing from the other folder. It compares immediate names without checking file contents, sizes or timestamps. Review the selection before copying.

Preview supports common images, a 16 KB excerpt of supported text files, and a count of direct folder entries. Select a folder and choose Calculate folder size in Preview for a cancellable scan. Large or unsupported files show details only. Changes from other apps may need F5. Use disposable files for first trials. File operations affect real data.

## Other modes

Launch `orbit-desktop.exe` for the floating dock or add `tasks` for the process monitor. The dock's rightmost × closes it. Tasks can terminate processes after confirmation, which can lose unsaved work.

## Building

The GitHub-hosted Windows workflow compiles x64 release mode with Cargo and packages the results with Inno Setup. The app uses egui, sysinfo and Windows APIs. The file browser is in [src/files.rs](src/files.rs), with storage and rendering helpers in [src/files](src/files).
