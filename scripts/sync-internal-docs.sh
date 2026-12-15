#!/bin/sh
# Restores local-only internal development docs from the local `internal-docs`
# branch into the current checkout/worktree without tracking them in public
# branches. The branch and its files must never be pushed to the public repo.
set -eu

BRANCH="${1:-internal-docs}"

if ! git rev-parse --verify --quiet "refs/heads/$BRANCH" >/dev/null; then
    echo "sync-internal-docs: local branch '$BRANCH' not found; nothing to restore" >&2
    exit 1
fi

EXCLUDE="$(git rev-parse --path-format=absolute --git-path info/exclude)"
mkdir -p "$(dirname "$EXCLUDE")"
touch "$EXCLUDE"

git ls-tree -r --name-only "$BRANCH" | while IFS= read -r path; do
    [ -n "$path" ] || continue
    mkdir -p "$(dirname "$path")"
    git restore --source="$BRANCH" --worktree -- "$path"
    pattern="/$path"
    if ! grep -Fxq "$pattern" "$EXCLUDE"; then
        printf '%s\n' "$pattern" >> "$EXCLUDE"
    fi
done

echo "sync-internal-docs: restored local internal docs from '$BRANCH' (ignored via .git/info/exclude)"
