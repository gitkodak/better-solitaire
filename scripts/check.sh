#!/usr/bin/env bash
# Everything worth checking before a commit: build, tests, lints, and known
# advisories against the dependencies. Stops at the first failure and shows
# the end of its output.
#
# cargo-audit is optional: `cargo install --locked cargo-audit` to enable
# that step.
set -uo pipefail
cd "$(dirname "$0")/.."

log="$(mktemp -t better-solitaire-check.XXXXXX)"
trap 'rm -f "$log"' EXIT

step() {
    local name="$1"
    shift
    printf '%-8s ' "$name"
    if "$@" >"$log" 2>&1; then
        echo ok
    else
        echo FAILED
        tail -40 "$log"
        exit 1
    fi
}

step build cargo build --release
step test cargo test --release
step clippy cargo clippy --release --all-targets -- -D warnings
if command -v cargo-audit >/dev/null 2>&1; then
    # Advisories against Linux-only crates eframe pulls in are reported as
    # warnings, not failures; real vulnerabilities fail.
    step audit cargo audit
else
    echo "audit    skipped (cargo install --locked cargo-audit)"
fi
echo "All checks passed."
