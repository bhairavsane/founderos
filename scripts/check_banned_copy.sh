#!/usr/bin/env bash
set -euo pipefail

echo "=== Verifying banned copy and jargon isolation ==="

SRC_DIR="apps/desktop/src"
COMPONENTS_DIR="apps/desktop/src/components"
FAILED=0

# 1. Banned marketing copy anywhere in apps/desktop/src
BANNED_PATTERNS=("Air-Gapped" "HIPAA" "GDPR" "600 MB" "Memory Budget ~600")

for pattern in "${BANNED_PATTERNS[@]}"; do
  # Exclude tests if any
  MATCHES=$(grep -rIn --exclude="*.test.*" --exclude="*.spec.*" -i "$pattern" "$SRC_DIR" 2>/dev/null || true)
  if [ -n "$MATCHES" ]; then
    echo "ERROR: Found banned copy '$pattern' in $SRC_DIR:"
    echo "$MATCHES"
    FAILED=1
  fi
done

# 2. Jargon permitted ONLY in Disclosure or Details components
JARGON_TERMS=("768-d" "L2-norm" "SHA-256" "FTS5")

for term in "${JARGON_TERMS[@]}"; do
  # Find in components, excluding files with Disclosure or Details in their filename
  MATCHES=$(grep -rIn --exclude="*Disclosure*.tsx" --exclude="*Details*.tsx" --exclude="*.test.*" -i "$term" "$COMPONENTS_DIR" 2>/dev/null || true)
  if [ -n "$MATCHES" ]; then
    echo "ERROR: Found jargon term '$term' outside Details/Disclosure component in $COMPONENTS_DIR:"
    echo "$MATCHES"
    FAILED=1
  fi
done

if [ "$FAILED" -ne 0 ]; then
  echo "FAIL: Banned copy or uncontained jargon detected."
  exit 1
fi

echo "PASS: No banned copy found and all technical jargon is isolated in Details/Disclosure components."
exit 0
