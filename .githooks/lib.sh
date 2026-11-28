# Shared helpers for svapna's git hooks. Sourced, not run.
# Hooks run under Git for Windows' bash (P1.0 M8).

readme_hint="See \"Building svapna\" in README.md for the setup steps."

fail() {
    printf '\n%s\n%s\n' "svapna hook: $1" "$readme_hint" >&2
    exit 1
}

# C12: a missing tool blocks the commit or push and names the tool.
require_tool() {
    command -v "$1" >/dev/null 2>&1 || fail "'$1' was not found on PATH. $2"
}

require_frontend() {
    [ -f app/package.json ] || fail "app/package.json is missing, so the frontend checks cannot run."
    require_tool pnpm "Install pnpm (the version in app/package.json \"packageManager\")."
    [ -d app/node_modules ] || fail "app/node_modules is missing. Run: pnpm --dir app install --frozen-lockfile"
}

run() {
    printf '\n==> %s\n' "$*"
    "$@" || fail "check failed: $*"
}

# C15: the frontend files that Prettier checks, as paths relative to the repo
# root. Keep this filter in step with Get-FrontendFiles in scripts/ci.ps1.
frontend_filter() {
    grep -E '^app/.+\.(ts|tsx|js|css|json|html)$' |
        grep -Ev '(^|/)node_modules/|^app/dist/|^app/src/generated/|^app/src-tauri/gen/|^app/src-tauri/target/' || true
}

# The subset of frontend files that ESLint lints.
eslint_filter() {
    grep -E '\.(ts|tsx|js)$' || true
}
