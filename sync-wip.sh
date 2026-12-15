#!/bin/sh
# Commits the WIP files (untracked on the main branch) onto origin/wip-files and pushes it.
# Usage: ./sync-wip.sh "message"
set -eu
cd "$(git rev-parse --show-toplevel)"

main=$(git rev-parse HEAD)
git diff --quiet HEAD -- . || main="$main-dirty"

git fetch -q origin wip-files

index=$(mktemp -u)
trap 'rm -f "$index"' EXIT
export GIT_INDEX_FILE="$index"
# the tree is exactly the files listed here: a file removed from the list is removed from wip-files
git read-tree --empty
git add -f \
  dotnet/r2CsRuntime/ManuallyImplemented.cs \
  dotnet/r2CsNative/ManualImpl_SimpleJsonCompat.cs \
  dotnet/r2CsNative/SimpleJson.cs \
  sync-wip.sh
tree=$(git write-tree)
unset GIT_INDEX_FILE

if [ "$tree" = "$(git rev-parse origin/wip-files^{tree})" ]; then
  echo "no changes in WIP files"
  exit 0
fi

c=$(printf '%s\n\nMain-Commit: %s\n' "${1:-wip}" "$main" \
  | git commit-tree "$tree" -p origin/wip-files)
git push origin "$c:refs/heads/wip-files"
