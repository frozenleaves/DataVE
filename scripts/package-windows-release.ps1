param(
    [string]$Version = "0.1.5"
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$targetDir = Join-Path $root "src-tauri\target\release"
$releaseDir = Join-Path $root "release\v$Version\windows-x64"
$portableDir = Join-Path $releaseDir "portable"

$exe = Join-Path $targetDir "datave.exe"
if (-not (Test-Path -LiteralPath $exe)) {
    throw "Release executable not found: $exe. Run 'pnpm tauri build --bundles nsis' first."
}

if (Test-Path -LiteralPath $releaseDir) {
    Remove-Item -LiteralPath $releaseDir -Recurse -Force
}
New-Item -ItemType Directory -Force -Path $releaseDir, $portableDir | Out-Null

Copy-Item -LiteralPath $exe -Destination (Join-Path $releaseDir "DataVE.exe")
Copy-Item -LiteralPath $exe -Destination (Join-Path $portableDir "DataVE.exe")
Copy-Item -LiteralPath (Join-Path $root "README.md") -Destination $portableDir
Copy-Item -LiteralPath (Join-Path $root "README_en.md") -Destination $portableDir
Copy-Item -LiteralPath (Join-Path $root "docs\acceptance.md") -Destination $portableDir
Copy-Item -LiteralPath (Join-Path $root "docs\release-notes\v$Version.md") -Destination $releaseDir
Copy-Item -LiteralPath (Join-Path $root "docs\release-notes\v$Version.md") -Destination $portableDir

$installer = Get-ChildItem -LiteralPath (Join-Path $targetDir "bundle\nsis") -Filter "*$Version*setup.exe" -ErrorAction SilentlyContinue |
    Select-Object -First 1
if ($installer) {
    Copy-Item -LiteralPath $installer.FullName -Destination $releaseDir
}

$portableZip = Join-Path $releaseDir "DataVE_${Version}_windows-x64-portable.zip"
Compress-Archive -Path (Join-Path $portableDir "*") -DestinationPath $portableZip -CompressionLevel Optimal

$hashFile = Join-Path $releaseDir "SHA256SUMS.txt"
$files = Get-ChildItem -LiteralPath $releaseDir -File | Where-Object { $_.Name -ne "SHA256SUMS.txt" }
$lines = foreach ($file in $files) {
    $hash = Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256
    "{0}  {1}" -f $hash.Hash.ToLowerInvariant(), $file.Name
}
$lines | Set-Content -LiteralPath $hashFile -Encoding ascii

Remove-Item -LiteralPath $portableDir -Recurse -Force

Write-Host "Release artifacts:"
Get-ChildItem -LiteralPath $releaseDir -File |
    Select-Object Name, Length, LastWriteTime |
    Format-Table -AutoSize
