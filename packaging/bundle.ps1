$ErrorActionPreference = 'Stop'
$base = 'https://github.com/gelenmedya/rustyfiles/releases/download/v1.3.2'
$hash = 'd2dbf7567b157bd3f2951fe3b04636045d84bef4e9a81e305388878e0611c2fc'
$zip = Join-Path $env:RUNNER_TEMP 'rustyfiles.zip'
Invoke-WebRequest "$base/rustyfiles-win-Portable.zip" -OutFile $zip -MaximumRetryCount 3
if ((Get-FileHash $zip -Algorithm SHA256).Hash -ne $hash) { throw 'RustyFiles digest mismatch' }
$stage = Join-Path $env:RUNNER_TEMP 'rf-stage'
Expand-Archive -LiteralPath $zip -DestinationPath $stage
$program = @(Get-ChildItem $stage -Recurse -File -Filter rustyfiles.exe |
    Where-Object { $_.Directory.Name -eq 'current' })
if ($program.Count -ne 1) {
    Get-ChildItem $stage -Recurse -Filter rustyfiles.exe | Select-Object FullName
    throw 'Unexpected upstream package layout'
}
New-Item -ItemType Directory -Path bundle | Out-Null
Copy-Item -LiteralPath $program[0].Directory.Parent.FullName -Destination bundle/RustyFiles -Recurse
Copy-Item packaging/RustyFiles-LICENSE.txt bundle/
Copy-Item README.md bundle/
if (!(Test-Path bundle/RustyFiles/current/rustyfiles.exe)) { throw 'Files component missing' }
