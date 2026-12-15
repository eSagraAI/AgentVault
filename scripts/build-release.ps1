# Builds release binaries, stages the portable ZIP and (when makensis is
# available via $env:MAKENSIS or .tools\NSIS) generates the per-user installer.
# Usage: powershell -ExecutionPolicy Bypass -File scripts/build-release.ps1
$ErrorActionPreference = "Stop"
$root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
Set-Location $root
$cargoToml = Get-Content (Join-Path $root "Cargo.toml") -Raw
if ($cargoToml -notmatch '(?m)^version\s*=\s*"([0-9]+\.[0-9]+\.[0-9]+)"') {
    throw "Could not read workspace version from Cargo.toml"
}
$version = $Matches[1]

$cargo = Join-Path $env:USERPROFILE ".cargo\bin\cargo.exe"
if (-not (Test-Path $cargo)) { $cargo = "cargo" }
& $cargo xtask release
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$stage = Join-Path $root "dist\AgentVault-$version-windows-x64"
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
New-Item -ItemType Directory -Path $stage -Force | Out-Null
New-Item -ItemType Directory -Path (Join-Path $stage "docs") -Force | Out-Null

foreach ($bin in @("agentvault.exe", "agentvault-mcp.exe", "av.exe", "agentvault-relay.exe")) {
    Copy-Item (Join-Path $root "target\release\$bin") (Join-Path $stage $bin)
}
foreach ($doc in @("LICENSE", "THIRD_PARTY_NOTICES.md", "README.md", "README.en.md", "README.zh-CN.md", "CHANGELOG.md")) {
    Copy-Item (Join-Path $root $doc) (Join-Path $stage $doc)
}
foreach ($doc in @("SECURITY.md", "MCP.md", "SYNC.md")) {
    Copy-Item (Join-Path $root "docs\$doc") (Join-Path $stage "docs\$doc")
}

$zip = Join-Path $root "dist\AgentVault-$version-windows-x64.zip"
if (Test-Path $zip) { Remove-Item $zip }
Compress-Archive -Path (Join-Path $stage "*") -DestinationPath $zip -CompressionLevel Optimal

$makensis = $env:MAKENSIS
if (-not $makensis) {
    $found = Get-ChildItem -Path (Join-Path $root ".tools") -Filter "makensis.exe" -Recurse -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($found) { $makensis = $found.FullName }
}
if ($makensis) {
    $installer = Join-Path $root "dist\AgentVault-Setup-$version.exe"
    & $makensis "/DAPP_VERSION=$version" "/DSOURCE_DIR=$stage" "/DOUT_FILE=$installer" "/DICON_FILE=$(Join-Path $root 'assets\branding\agentvault.ico')" (Join-Path $root "packaging\windows\installer.nsi")
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
} else {
    Write-Warning "makensis.exe not found (set MAKENSIS or extract NSIS into .tools). Skipping installer."
}

function Get-Sha256([string]$Path) {
    $sha = [System.Security.Cryptography.SHA256]::Create()
    $stream = [System.IO.File]::OpenRead($Path)
    try {
        $bytes = $sha.ComputeHash($stream)
        return (-join ($bytes | ForEach-Object { $_.ToString("x2") }))
    } finally {
        $stream.Dispose()
        $sha.Dispose()
    }
}
$artifacts = Get-ChildItem (Join-Path $root "dist") -File | Where-Object { $_.Name -like "AgentVault-*" }
$lines = foreach ($file in $artifacts) {
    $hash = Get-Sha256 $file.FullName
    "$hash  $($file.Name)"
}
$lines | Set-Content (Join-Path $root "dist\SHA256SUMS.txt") -Encoding ascii
Write-Host "Release artifacts ready in dist\"
Get-ChildItem (Join-Path $root "dist") -File | Select-Object Name, Length
