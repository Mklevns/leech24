#!/usr/bin/env bash
# Package an exact Git commit. Run from a checkout, not an unpacked tarball.
set -euo pipefail
cd "$(dirname "$0")/.."
commit=$(git rev-parse --verify "${1:-HEAD}^{commit}")
out=${2:-dist}
version=$(git show "$commit:Cargo.toml" | sed -n 's/^version = "\(.*\)"$/\1/p')
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+(-research)?$ ]] || exit 1
name="leech24-v$version"
mkdir -p "$out"
git -c tar.umask=0022 archive --format=tar --prefix="$name/" "$commit" | gzip -n -9 > "$out/$name.tar.gz"
printf '%s\n' "$commit" > "$out/COMMIT"
git ls-tree -r "$commit" > "$out/TREE.txt"
(cd "$out" && sha256sum "$name.tar.gz" COMMIT TREE.txt > SHA256SUMS)
