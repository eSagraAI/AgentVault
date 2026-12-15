# Restores local-only internal development docs from the local `internal-docs`
# branch into the current checkout/worktree without tracking them in public
# branches. The branch and its files must never be pushed to the public repo.
param(
    [string]$Branch = "internal-docs"
)

$ErrorActionPreference = "Stop"

& git rev-parse --verify --quiet "refs/heads/$Branch" *> $null
if ($LASTEXITCODE -ne 0) {
    Write-Error "sync-internal-docs: local branch '$Branch' not found; nothing to restore"
    exit 1
}

$exclude = (& git rev-parse --path-format=absolute --git-path info/exclude).Trim()
$excludeDir = Split-Path -Parent $exclude
if ($excludeDir) { New-Item -ItemType Directory -Force -Path $excludeDir | Out-Null }
if (-not (Test-Path $exclude)) { New-Item -ItemType File -Path $exclude | Out-Null }
$existing = @(Get-Content $exclude -ErrorAction SilentlyContinue)

$paths = & git ls-tree -r --name-only $Branch
foreach ($path in $paths) {
    if (-not $path) { continue }
    $parent = Split-Path -Parent $path
    if ($parent) { New-Item -ItemType Directory -Force -Path $parent | Out-Null }
    & git restore --source=$Branch --worktree -- $path
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    $pattern = "/$path"
    if ($existing -notcontains $pattern) {
        Add-Content -Path $exclude -Value $pattern
        $existing += $pattern
    }
}

Write-Host "sync-internal-docs: restored local internal docs from '$Branch' (ignored via .git/info/exclude)"
