#!/bin/sh
# Install ocelot git hooks (scripts/hooks/pre-commit -> .git/hooks/pre-commit).
# Usage: ./scripts/setup-git-hooks.sh

set -eu

REPO_ROOT=$(git rev-parse --show-toplevel 2>/dev/null) || {
    echo "setup-git-hooks: not inside a git repository" >&2
    exit 1
}

HOOK_SRC="$REPO_ROOT/scripts/hooks/pre-commit"
HOOK_DST="$REPO_ROOT/.git/hooks/pre-commit"

if [ ! -f "$HOOK_SRC" ]; then
    echo "setup-git-hooks: missing $HOOK_SRC" >&2
    exit 1
fi

chmod +x "$HOOK_SRC"

if [ -f "$HOOK_DST" ] && ! grep -q "ocelot pre-commit hook" "$HOOK_DST"; then
    backup="$HOOK_DST.local-backup.$(date +%Y%m%d%H%M%S)"
    cp "$HOOK_DST" "$backup"
    echo "setup-git-hooks: existing hook backed up to $backup"
fi

cp "$HOOK_SRC" "$HOOK_DST"
chmod +x "$HOOK_DST"
echo "setup-git-hooks: installed $HOOK_DST"

# Optional: also install the pre-commit framework hooks if available.
if command -v pre-commit >/dev/null 2>&1; then
    (cd "$REPO_ROOT" && pre-commit install --hook-type pre-commit) \
        || echo "setup-git-hooks: pre-commit framework install failed (optional)" >&2
else
    echo "setup-git-hooks: pre-commit framework not installed; native hook only (optional)"
fi

echo "setup-git-hooks: done. Tools not yet installed (gitleaks, cargo-audit, cargo) will be skipped with warnings until present."
