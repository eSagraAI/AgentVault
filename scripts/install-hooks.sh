#!/usr/bin/env sh
# Enables the tracked local Git hooks in .githooks/.
set -eu
cd "$(dirname "$0")/.."
git config core.hooksPath .githooks
chmod +x .githooks/pre-commit .githooks/pre-push 2>/dev/null || true
echo "Local hooks enabled from .githooks/"
