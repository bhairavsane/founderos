#!/usr/bin/env bash
set -euo pipefail

echo "=== Verifying DevGallery is excluded from production build ==="

DIST_DIR="apps/desktop/dist"

if [ ! -d "$DIST_DIR" ]; then
  echo "ERROR: $DIST_DIR does not exist. Run npm run build first."
  exit 1
fi

BANNED_STRINGS=("Component gallery" "DevPrimitivesSection" "DevFixturesSection" "generateSyntheticAssets")
LEAK_FOUND=0

for str in "${BANNED_STRINGS[@]}"; do
  if grep -rq "$str" "$DIST_DIR" 2>/dev/null; then
    echo "ERROR: Found leaked dev gallery string '$str' in $DIST_DIR"
    LEAK_FOUND=1
  fi
done

if [ "$LEAK_FOUND" -ne 0 ]; then
  echo "FAIL: DevGallery code leaked into production build artifacts."
  exit 1
fi

echo "PASS: DevGallery is strictly excluded from production build."
exit 0
