#!/usr/bin/env bash
# Tells whether the OpenAI plugin listing changed between two refs.
#
#   scripts/openai-plugin-changed.sh <previous-ref> <ref>
#
# plugin.json carries the release version, which moves on every CLI release.
# OpenAI reviews each uploaded ZIP, so a version-only bump is not a reason to
# upload. This compares packaging/openai/smbcloud/ at the two refs with
# `.version` removed from plugin.json.
#
# Prints one changed file per line on stdout (nothing when only the version
# moved) and always exits 0, so callers test for empty output. A previous ref
# that does not exist counts as "everything changed". Errors exit non-zero.
set -euo pipefail

[ $# -eq 2 ] || { echo "usage: $0 <previous-ref> <ref>" >&2; exit 2; }
command -v jq >/dev/null || { echo "jq is required" >&2; exit 2; }

prev="$1"
ref="$2"
dir="packaging/openai/smbcloud"

git rev-parse --verify --quiet "$ref^{commit}" >/dev/null \
  || { echo "unknown ref: $ref" >&2; exit 2; }

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

export_tree() {
  local rev="$1" out="$2"
  mkdir -p "$out"
  git archive "$rev" "$dir" | tar -x -C "$out"
  local manifest="$out/$dir/plugin.json"
  if [ -f "$manifest" ]; then
    jq -S 'del(.version)' "$manifest" > "$manifest.tmp" && mv "$manifest.tmp" "$manifest"
  fi
}

if ! git rev-parse --verify --quiet "$prev^{commit}" >/dev/null; then
  echo "no previous ref '$prev'; treating the whole package as changed" >&2
  git ls-tree -r --name-only "$ref" -- "$dir"
  exit 0
fi

export_tree "$prev" "$tmp/prev"
export_tree "$ref" "$tmp/new"

changed="$(cd "$tmp" && diff -rq "prev/$dir" "new/$dir" || true)"
if [ -z "$changed" ]; then
  echo "no listing change between $prev and $ref (version bump only)" >&2
  exit 0
fi

# diff -rq lines: "Files a and b differ" / "Only in <dir>: <name>"
printf '%s\n' "$changed" | sed -E \
  -e "s#^Files prev/(.*) and new/.* differ\$#\1#" \
  -e "s#^Only in prev/([^:]*): (.*)\$#\1/\2#" \
  -e "s#^Only in new/([^:]*): (.*)\$#\1/\2#"
