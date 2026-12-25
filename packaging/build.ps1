# Run from the Orbit checkout on a Windows x64 build machine.
$ErrorActionPreference = 'Stop'
$pin = '2b7940947639e814be8354182bf47145d4df56d2'
$root = Resolve-Path "$PSScriptRoot/.."
Set-Location $root
if ((git -C upstream rev-parse HEAD) -ne $pin) { throw "Expected RustyFiles $pin" }
$manifest = 'upstream/crates/rf-app/Cargo.toml'
$entry = 'upstream/crates/rf-app/src/main.rs'
# Keep the upstream lockfile, GPUI patches, resources and manifest. Only the
# executable entry point and its dependency on Orbit change during this build.
$toml = Get-Content -Raw $manifest
if (!$toml.Contains('[dependencies]')) { throw 'Unexpected upstream manifest' }
if (!$toml.Contains('orbit-desktop =')) {
    $toml.Replace('[dependencies]', "[dependencies]" + [Environment]::NewLine + 'orbit-desktop = { path = "../../.." }') |
        Set-Content $manifest -Encoding utf8NoBOM
}
Copy-Item src/main.rs $entry -Force
Push-Location upstream
try {
    cargo build --release -p rf-app -p rf-dialog -p rf-shellguard -p rf-elevate
    if ($LASTEXITCODE) { throw 'Orbit compilation failed' }
} finally {
    Pop-Location
}
$out = 'upstream/target/release'
New-Item -ItemType Directory -Path bundle -Force | Out-Null
Copy-Item "$out/rustyfiles.exe" bundle/orbit-desktop.exe
Copy-Item "$out/rustyfiles.exe" bundle/Orbit-Files.exe
foreach ($name in 'directlook.exe','rustyfiles_dialog.dll','rustyfiles-shellguard.exe','rustyfiles-elevated.exe') {
    Copy-Item "$out/$name" bundle/
}
Copy-Item upstream/LICENSE bundle/RustyFiles-LICENSE.txt
Copy-Item README.md bundle/
