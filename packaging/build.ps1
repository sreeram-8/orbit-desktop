# Run from the Orbit checkout on a Windows x64 build machine.
$ErrorActionPreference = 'Stop'
$pin = '2b7940947639e814be8354182bf47145d4df56d2'
$root = Resolve-Path "$PSScriptRoot/.."
Set-Location $root
if ((git -C upstream rev-parse HEAD) -ne $pin) { throw "Expected RustyFiles $pin" }
$manifest = 'upstream/crates/rf-app/Cargo.toml'
$entry = 'upstream/crates/rf-app/src/main.rs'
# Keep upstream GPUI patches and resources. Link Orbit into the app binary
# and point the DirectLook compatibility launcher at the packaged binary.
$toml = Get-Content -Raw $manifest
if (!$toml.Contains('[dependencies]')) { throw 'Unexpected upstream manifest' }
if (!$toml.Contains('orbit-desktop =')) {
    $toml.Replace('[dependencies]', "[dependencies]" + [Environment]::NewLine + 'orbit-desktop = { path = "../../.." }') |
        Set-Content $manifest -Encoding utf8NoBOM
}
Copy-Item src/main.rs $entry -Force
$preview = 'upstream/crates/rf-launcher/src/directlook.rs'
$source = Get-Content -Raw $preview
$source = $source.Replace('me.with_file_name("rustyfiles.exe")', 'me.with_file_name("orbit-desktop.exe")')
if (!$source.Contains('me.with_file_name("orbit-desktop.exe")')) { throw 'Unexpected preview launcher' }
Set-Content $preview $source -Encoding utf8NoBOM
New-Item -ItemType Directory -Path bundle -Force | Out-Null
Push-Location upstream
try {
    & "$PSScriptRoot/notices.ps1"
    cargo build --locked --release -p rf-launcher --bin directlook
    if ($LASTEXITCODE -or !(Test-Path 'target/release/directlook.exe')) { throw 'Missing preview launcher' }
    cargo build --locked --release -p rf-app -p rf-dialog -p rf-shellguard -p rf-elevate
    if ($LASTEXITCODE) { throw 'Orbit compilation failed' }
} finally {
    Pop-Location
}
$out = 'upstream/target/release'
Copy-Item "$out/rustyfiles.exe" bundle/orbit-desktop.exe
Copy-Item "$out/rustyfiles.exe" bundle/Orbit-Files.exe
foreach ($name in 'directlook.exe','rustyfiles_dialog.dll','rustyfiles-shellguard.exe','rustyfiles-elevated.exe') {
    Copy-Item "$out/$name" bundle/
}
Copy-Item upstream/LICENSE bundle/RustyFiles-LICENSE.txt
Copy-Item README.md bundle/
