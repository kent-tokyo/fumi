#!/usr/bin/env bash
# Type-checks embedding fumi-reader from TypeScript, the way an app does:
# `import ... from "fumi-reader"` resolved through package.json "exports"
# to the built dist/*.d.ts. Run scripts/build.sh first.
# Usage: test/types/check.sh [typescript version]
set -euo pipefail
cd "$(dirname "$0")"
ts="${1:-7.0.2}"
test -f ../../dist/fumi-reader.d.ts || { echo "dist/ is missing: run scripts/build.sh" >&2; exit 1; }
mkdir -p node_modules
ln -sfn ../../.. node_modules/fumi-reader
for config in tsconfig.json tsconfig.nodenext.json; do
  echo "tsc -p $config (typescript $ts)"
  npx --yes -p "typescript@$ts" tsc -p "$config"
done
