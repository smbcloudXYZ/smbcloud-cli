#!/usr/bin/env bash
# Point packaging/registry/agent.json at a published release: set the version, the npx package
# version, the download URLs and the sha256 of each download. The assets are downloaded and hashed
# here, so the entry records what the release serves.
#
#   packaging/registry/update-agent.sh v1.3.2
set -euo pipefail

tag=${1:?usage: packaging/registry/update-agent.sh <tag, e.g. v1.3.2>}
repo=smbcloudXYZ/smbcloud-cli
here=$(cd "$(dirname "$0")" && pwd)
dist=$(mktemp -d)
trap 'rm -rf "$dist"' EXIT

gh release download "$tag" --repo "$repo" --pattern 'smb-*' --dir "$dist"

# registry platform key -> release asset name
platforms=(
  "darwin-aarch64 smb-macos-arm64.tar.gz"
  "darwin-x86_64 smb-macos-amd64.tar.gz"
  "linux-aarch64 smb-linux-arm64"
  "linux-x86_64 smb-linux-amd64"
  "windows-aarch64 smb-win-arm64.exe"
  "windows-x86_64 smb-win-amd64.exe"
)

json=$(jq --arg v "${tag#v}" \
  '.version = $v | .distribution.npx.package = "@smbcloud/cli@" + $v' "$here/agent.json")
for entry in "${platforms[@]}"; do
  read -r platform asset <<<"$entry"
  [ -f "$dist/$asset" ] || { echo "missing $asset in $tag" >&2; exit 1; }
  if command -v sha256sum >/dev/null 2>&1; then
    sha=$(sha256sum "$dist/$asset" | cut -d' ' -f1)
  else
    sha=$(shasum -a 256 "$dist/$asset" | cut -d' ' -f1)
  fi
  url="https://github.com/$repo/releases/download/$tag/$asset"
  json=$(jq --arg p "$platform" --arg u "$url" --arg s "$sha" \
    '.distribution.binary[$p].archive = $u | .distribution.binary[$p].sha256 = $s' <<<"$json")
done
printf '%s\n' "$json" > "$here/agent.json"
echo "packaging/registry/agent.json now points at $tag"
