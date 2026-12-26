#!/usr/bin/env bash
# RFC-088 Amendment A1 §3: what `store` in release.yaml does before and between its secret steps - finding
# the one .msix package and making an empty upload-root folder for the Store CLI's own TMP/TEMP. Shared by
# `store` and by release.yaml's manual-run rehearsal, so both exercise exactly the same path logic, never two
# copies that could drift apart.
#
#   store-upload-prep.sh MSIX_DIR RUNNER_TEMP
#
# MSIX_DIR: the folder that holds exactly one *.msix.
# RUNNER_TEMP: the runner's own temp folder, Windows-style (${{ runner.temp }}). The empty upload root is
# made directly under it, as a Windows path - not a Git Bash path like "$(pwd)/..." (Amendment A1 F2) - since
# it is handed to msstore.exe, a native Windows program, as TMP and TEMP; omriss uses exactly this shape, and
# has measured that msstore.exe and a Git Bash reader then agree on where its own Upload.zip lands.
#
# Writes MSIX_PATH and STORE_UPLOAD_ROOT to $GITHUB_ENV when running in Actions; always prints both, so a
# manual rehearsal step can show them without $GITHUB_ENV.
set -euo pipefail

die() { echo "::error::store-upload-prep: $*" >&2; exit 1; }

msix_dir=${1:-}; runner_temp=${2:-}
[ -n "$msix_dir" ] && [ -n "$runner_temp" ] || die "usage: store-upload-prep.sh MSIX_DIR RUNNER_TEMP"

files=("$msix_dir"/*.msix)
[ -e "${files[0]}" ] || die "no .msix in $msix_dir"
[ "${#files[@]}" -eq 1 ] || die "expected exactly one .msix in $msix_dir, found ${#files[@]}"
msix_path=${files[0]}

# A Windows path, built with backslashes, whether or not $runner_temp already ends in one.
upload_root="${runner_temp%\\}\\store-upload-root"

# mkdir needs a path its own libc understands; cygpath (Git Bash's own) turns the Windows path above into
# the Unix-style one Git Bash's coreutils accept. msstore.exe is never given this converted form - only the
# Windows-style $upload_root, as TMP/TEMP.
mkdir_path=$upload_root
if command -v cygpath >/dev/null 2>&1; then mkdir_path=$(cygpath -u "$upload_root"); fi
mkdir -p "$mkdir_path"

echo "MSIX_PATH=$msix_path"
echo "STORE_UPLOAD_ROOT=$upload_root"
if [ "${GITHUB_ACTIONS:-}" = true ] && [ -n "${GITHUB_ENV:-}" ]; then
  {
    echo "MSIX_PATH=$msix_path"
    echo "STORE_UPLOAD_ROOT=$upload_root"
  } >> "$GITHUB_ENV"
fi
