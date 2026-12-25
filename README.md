# Orbit Desktop

Orbit Desktop 0.2.0 is an experimental Windows x64 suite. The dock and process monitor use Rust, egui, Windows APIs and sysinfo. Files launches the actual [RustyFiles 1.3.2](https://github.com/gelenmedya/rustyfiles/releases/tag/v1.3.2) application as a separate process. It keeps its own branding and interface.

## Choose a download

Open a successful [Windows build](https://github.com/sreeram-8/orbit-desktop/actions/workflows/windows.yml) and download one artifact.

- **Orbit-Setup-x64** contains a per-user installer. It adds Start menu shortcuts and an uninstall entry. It does not enable startup, replace Explorer or launch the app automatically.
- **Orbit-Portable-x64** contains the same suite without setup. Extract the whole folder and keep RustyFiles beside orbit-desktop.exe.

Close older windows before switching versions. Use the folder button for RustyFiles or run `orbit-desktop.exe files "C:\Windows"` to request a folder. The × at the right closes the dock. Files and Tasks stay open independently. Orbit requests separate Files preferences under %LOCALAPPDATA%\Orbit Desktop\Files. An existing RustyFiles instance may handle launch requests.

To preserve Windows defaults, decline optional shell integration and default file manager prompts in RustyFiles. If enabled, undo them inside RustyFiles before uninstalling Orbit from Installed apps. Preferences are retained. These unsigned previews have not been interactively tested.

## Bundling

GitHub Actions downloads the upstream portable ZIP, checks its pinned SHA-256, preserves the distribution and includes the [MIT notice](packaging/RustyFiles-LICENSE.txt). The upstream setup file is never run. Inno Setup builds the combined installer on the Windows runner.

## Build on a separate Windows development machine

With a current stable Rust MSVC toolchain, Visual C++ build tools and a Windows SDK available, open PowerShell in the folder containing Cargo.toml. Cargo will need access to download dependencies on first build.

```powershell
cargo build --release
```

Choose one launch command per window.

```powershell
.\target\release\orbit-desktop.exe
.\target\release\orbit-desktop.exe files
.\target\release\orbit-desktop.exe tasks
```

## Controls and scope

- The default view floats near the bottom of the primary display. Click the four-dot menu to open Files or Tasks, start or cancel a five-minute timer, or quit the dock. Files and Tasks run in independent processes. Escape dismisses the menu or volume slider.
- The CPU graph opens Tasks. The status pill shows the time and either battery percentage or the date. Click its speaker to reveal the system volume slider. Moving the slider changes the default multimedia output volume. The CPU and status pills hide on smaller screens.
- The center pill displays title and artist when a Windows media session is available. Click to request play or pause. The artwork is decorative. With no track, click Focus to start a five-minute timer. A timer takes priority over the track. Click the countdown to cancel or the completion message to dismiss. Timers end when the dock closes.
- Click the folder to open Files. Click a running app to bring it forward or click the active app to minimize it. Hover for a title. The round button at the end opens Tasks or cycles through pages when there are more windows than slots.
- If the bundled process cannot start, Orbit opens its basic file browser. A plain Cargo build alone uses this fallback. Start with a disposable folder when trying file operations.
- Tasks updates about once a second. CPU readings need a second sample. Sort by memory, CPU or process name. Ending a task can lose unsaved work. The app requests termination only after confirmation and checks the process name and start time again.
- Orbit leaves Explorer, Windows shortcuts, startup and taskbar settings alone. The dock is an always-on-top window and can cover content. It does not reserve screen space, replicate the notification area or handle multiple monitors independently. Windows can restrict foreground activation and process access.
- The basic fallback lacks copy, move, undo and tabs. Tasks does not manage services or startup programs.
- The translucent violet panels, four-dot launcher and resizing center pill are inspired by the supplied video at 00:03–00:08. The design uses tinted transparency without background blur. The alert is local to the timer. Windows notification mirroring, clipboard monitoring and the reel's full dashboard are outside this version. See [dock.rs](src/dock.rs) for layout and [status.rs](src/status.rs) for Windows data.

## Before everyday use

On a separate test system, check window switching, minimized windows, display scaling and dock positioning. Verify navigation, name conflicts and recycling with disposable data. Check process readings against Windows Task Manager and use only a disposable process to evaluate termination.
