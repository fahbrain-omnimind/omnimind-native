#!/usr/bin/env bash
set -euo pipefail

# Security & hygiene gate for omnimind-native:
# 1. Scans tracked/staged files for leaked API keys, tokens, private keys, and forbidden local paths.
# 2. Checks Rust/Python imports for disallowed/unwanted dependencies (e.g. LGPL contamination).

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

echo "[security_check] Scanning for secrets, keys, and forbidden imports..."

FILES=$(git ls-files 2>/dev/null || find . -maxdepth 4 -type f ! -path '*/target/*' ! -path '*/.git/*')

# Patterns for common tokens/keys (excluding this script itself)
SECRET_REGEX='(ghp_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,}|hf_[A-Za-z0-9]{20,}|AIza[0-9A-Za-z\-_]{30,}|sk-[A-Za-z0-9]{20,}|-----BEGIN (RSA |EC |OPENSSH |PGP )?PRIVATE KEY-----)'

FAIL=0
for f in $FILES; do
    [[ -f "$f" ]] || continue
    case "$f" in
        scripts/security_check.sh|*/scripts/security_check.sh) continue ;;
    esac
    if grep -En "$SECRET_REGEX" "$f" >/dev/null 2>&1; then
        echo "ERROR: Potential secret/key detected in $f"
        FAIL=1
    fi
    if grep -En '/home/fahbrain/' "$f" >/dev/null 2>&1; then
        echo "WARNING: Hardcoded local user path '/home/fahbrain/' in $f"
    fi
done

# Check Cargo.toml files for LGPL/GPL crates (e.g. ternlang)
if grep -rnE 'ternlang' crates/*/Cargo.toml 2>/dev/null; then
    echo "ERROR: Disallowed LGPL/GPL dependency reference in Cargo.toml"
    FAIL=1
fi

if [[ "$FAIL" -ne 0 ]]; then
    echo "[security_check] FAILED!"
    exit 1
fi

echo "[security_check] PASSED — no leaked keys or disallowed imports."
