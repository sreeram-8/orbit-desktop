# Orbit Desktop 0.4.0 · Windows x64 preview

Orbit combines a floating dock, a process monitor and **RustyFiles 1.3.4**. The Files window uses the upstream GPUI interface, file engine, menus and settings. It retains the RustyFiles name and graphics inside the window. This is an independent Orbit build.

## Open Files

Choose a successful [Windows build](https://github.com/sreeram-8/orbit-desktop/actions/workflows/windows.yml). The hosted job compiles and packages the app. It does not exercise the UI. Builds are unsigned.

| Package | How to open Files |
| --- | --- |
| Orbit-Portable-x64 | Extract the entire ZIP to a new folder. Keep the helpers beside the executables and open **Orbit-Files.exe**. |
| Orbit-Setup-x64 | Close older Orbit windows. Install for your Windows account, then select **Orbit Files** from Start. |

You can also use the folder button on Orbit Dock. The dock and task monitor have their own windows. The rightmost × closes the Orbit dock.

- **Navigation** — open Home for pinned folders and drives. Use Ctrl+T for another tab and Ctrl+L to enter a path.
- **Layout** — use the view controls to adjust the details, preview and pane layout. Settings, display scale, Windows transparency and first-run prompts affect what you see.
- **Configuration** — Files uses `%LOCALAPPDATA%\Orbit Desktop\Files` and a separate window identity. It does not import your existing RustyFiles session, layout or saved preferences. No separate RustyFiles installation is required.
- **Windows integration** — leave optional default file manager, shell, dock and startup switches off to keep Windows as it is. These can affect Windows beyond the app. Disable any options you turned on before uninstalling from Installed apps. Preferences remain on disk.

File operations affect real files. Use disposable data when evaluating the preview. Use the Orbit builds for updates. The upstream installer and updater are not included.

## Source and attribution

This preview has not been cleared for commercial distribution. The package includes upstream notices, Unicode and icon notices, font licenses, and a Cargo dependency inventory with license files found at build time. The inventory may include unlinked crates or omit notices in nonstandard locations. Review the actual shipped assets, third-party license obligations and branding before distributing a release.

Files incorporates [RustyFiles by Özer Güzel (gelenmedya)](https://github.com/gelenmedya/rustyfiles/tree/2b7940947639e814be8354182bf47145d4df56d2), copyright © 2026 Özer Güzel, under the [MIT license](https://github.com/gelenmedya/rustyfiles/blob/2b7940947639e814be8354182bf47145d4df56d2/LICENSE). The original license is distributed as `RustyFiles-LICENSE.txt`. The upstream project does not publish or endorse this Orbit build.

The [Windows workflow](.github/workflows/windows.yml) checks out that exact source revision into a dedicated `upstream` build directory. [build.ps1](packaging/build.ps1) adapts the build checkout's binary entry point to [Orbit's mode dispatcher](src/main.rs) and adds [the Orbit library](src/orbit.rs) as a path dependency. The file manager library stays unmodified. Cargo uses the upstream workspace, patches, Windows resource build and lockfile as its starting point, resolving the extra Orbit dependencies during the build.

The portable package has two filenames for the same compiled program. `orbit-desktop.exe` starts the dock by default, `orbit-desktop.exe tasks` opens Tasks and `orbit-desktop.exe files` opens Files. The installer needs only the main executable plus the companion programs, dialog library and notices. Building the root Cargo library alone does not produce the complete application.
