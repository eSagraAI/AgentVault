# Enables the tracked local Git hooks in .githooks/.
$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")
git config core.hooksPath .githooks
Write-Host "Local hooks enabled from .githooks/"
