# Collect upstream notices and available crate licenses from the hosted build.
# This is an inventory, not a determination of the licenses of linked objects.
$ErrorActionPreference = 'Stop'
$dir = Join-Path $PSScriptRoot '../bundle'
Copy-Item "$PSScriptRoot/*-OFL.txt" $dir
Copy-Item THIRD-PARTY-NOTICES.md "$dir/RustyFiles-THIRD-PARTY-NOTICES.md"
Copy-Item crates/rf-app/assets/emoji/unicode-license.txt $dir
Copy-Item crates/rf-ui/assets/icons/LICENSE-LUCIDE "$dir/Lucide-LICENSE.txt"

$metadata = cargo metadata --format-version 1 --filter-platform x86_64-pc-windows-msvc
if ($LASTEXITCODE) {throw 'Cannot inventory dependencies'}
$packages = ($metadata | ConvertFrom-Json -AsHashtable).packages
$path = Join-Path $dir 'Dependency-notices.txt'
$writer = [System.IO.StreamWriter]::new($path, $false, [System.Text.Encoding]::UTF8)
try {
    $writer.WriteLine('Windows Cargo workspace inventory. Includes build and development dependencies.')
    $writer.WriteLine('Text files are reproduced where present. An entry alone is not license clearance.')
    foreach ($pkg in ($packages | Sort-Object name,version)) {
        $writer.WriteLine("`n==== $($pkg.name) $($pkg.version)  |  $($pkg.license) ====")
        $writer.WriteLine([string]$pkg.repository)
        $folder = Split-Path -Parent $pkg.manifest_path
        $notices = @(Get-ChildItem -LiteralPath $folder -File | Where-Object {
            $_.Name -match '^(LICENSE|LICENCE|COPYING|NOTICE|COPYRIGHT|UNLICENSE)([-._].*)?$' -and
            $_.Extension -notin '.rs','.exe','.dll','.png','.pdf'
        })
        if ($pkg.license_file) {
            $specific = [IO.Path]::GetFullPath($pkg.license_file,$folder)
            if (Test-Path -LiteralPath $specific -PathType Leaf) { $notices += Get-Item -LiteralPath $specific }
        }
        foreach ($file in ($notices | Sort-Object FullName -Unique)) {
            $writer.WriteLine("---- $($file.Name) ----")
            $writer.WriteLine([IO.File]::ReadAllText($file.FullName))
        }
    }
} finally {
    $writer.Dispose()
}
if (!(Select-String -Path $path -SimpleMatch 'Apache License' -Quiet)) { throw 'Missing Apache license text' }
