#!/usr/bin/env bash
# Downloads the Windows x64 speech runtimes that ship inside the OpenSkydive installer:
#   - sherpa-onnx  (sherpa-onnx-offline.exe + DLLs)  -> runs Parakeet TDT v3
#                  (sherpa-onnx-offline-tts.exe + espeak-ng-data) -> speaks natural Piper voices
#   - whisper.cpp  (whisper-cli.exe, whisper-server.exe + DLLs) -> runs Whisper models
# and places them in src-tauri/runtimes/{sherpa-onnx,whisper}/, which tauri.conf.json bundles.
#
# Usage (from apps/desktop, e.g. in CI with GH_TOKEN set):
#   bash scripts/fetch-runtimes.sh
# Pin versions with SHERPA_VERSION=v1.13.x / WHISPER_VERSION=v1.7.x (sherpa defaults to v1.13.8,
# whisper to the newest release
# that has the asset). For offline testing, point SHERPA_ARCHIVE / WHISPER_ARCHIVE at local files.
set -euo pipefail

cd "$(dirname "$0")/.."
DEST="src-tauri/runtimes"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

SHERPA_REPO="k2-fsa/sherpa-onnx"
# Pinned: sherpa-onnx 2.x dropped the built-in espeak frontend that Piper voices need.
SHERPA_DEFAULT="v1.13.8"  # keep in step with PINNED_VERSION in src-tauri/src/sherpa_native.rs
SHERPA_ASSET_RE='win-x64-shared.*[.]tar[.]bz2$'
WHISPER_REPO="ggml-org/whisper.cpp"
WHISPER_ASSET_RE='^whisper-bin-x64[.]zip$'

# Prints "<url>" of the first (newest) non-prerelease release asset matching a regex.
resolve_asset() {
  local repo="$1" version="$2" re="$3" endpoint filter
  if [[ "$version" == "latest" ]]; then
    endpoint="repos/$repo/releases?per_page=20"
    filter="[.[] | select(.draft | not) | select(.prerelease | not)]"
  else
    endpoint="repos/$repo/releases/tags/$version"
    filter="[.]"
  fi
  gh api "$endpoint" --jq "$filter | map([.assets[] | select(.name | test(\"$re\")) | select(.name | test(\"cuda|gpu|directml|debug|relwithdebinfo\"; \"i\") | not)] | sort_by(.name | length) | .[0]) | map(select(. != null)) | .[0].browser_download_url // empty"
}

download() {
  local url="$1" out="$2"
  echo "  downloading $url"
  curl -fL --retry 4 --retry-delay 3 -o "$out" "$url"
}

# Copies the runner exe plus every DLL found next to it or in sibling lib/ bin/ folders.
install_runner() {
  local tree="$1" exe_name="$2" target="$3"
  local exe
  exe="$(find "$tree" -type f -iname "$exe_name" | head -n 1)"
  if [[ -z "$exe" ]]; then
    echo "error: $exe_name not found in archive" >&2
    exit 1
  fi
  rm -rf "$target"
  mkdir -p "$target"
  cp "$exe" "$target/"
  local root
  root="$(dirname "$(dirname "$exe")")"
  while IFS= read -r dll; do
    [[ -e "$target/$(basename "$dll")" ]] || cp "$dll" "$target/"
  done < <(find "$(dirname "$exe")" "$root" -maxdepth 2 -type f -iname '*.dll')
  # Licenses travel with the binaries
  find "$tree" -maxdepth 3 -type f \( -iname 'LICENSE*' -o -iname 'COPYING*' \) | head -n 3 | while read -r lic; do
    cp "$lic" "$target/$(basename "$lic").txt" 2>/dev/null || true
  done
}

extract_zip() {
  local zip="$1" out="$2"
  mkdir -p "$out"
  if command -v unzip >/dev/null 2>&1; then
    unzip -q -o "$zip" -d "$out"
  elif command -v 7z >/dev/null 2>&1; then
    7z x -y -o"$out" "$zip" >/dev/null
  else
    tar -xf "$zip" -C "$out"
  fi
}

echo "==> sherpa-onnx"
sherpa_archive="${SHERPA_ARCHIVE:-}"
if [[ -z "$sherpa_archive" ]]; then
  url="$(resolve_asset "$SHERPA_REPO" "${SHERPA_VERSION:-$SHERPA_DEFAULT}" "$SHERPA_ASSET_RE")"
  [[ -n "$url" ]] || { echo "error: no sherpa-onnx Windows asset found" >&2; exit 1; }
  sherpa_archive="$WORK/sherpa.tar.bz2"
  download "$url" "$sherpa_archive"
  SHERPA_URL="$url"
fi
mkdir -p "$WORK/sherpa"
tar -xjf "$sherpa_archive" -C "$WORK/sherpa"
install_runner "$WORK/sherpa" "sherpa-onnx-offline.exe" "$DEST/sherpa-onnx"

# Natural talk-back voices: the text-to-speech runner from the same archive (same DLLs),
# plus the pronunciation data every Piper voice needs. Voices download in the app.
tts_exe="$(find "$WORK/sherpa" -type f -iname 'sherpa-onnx-offline-tts.exe' | head -n 1)"
if [[ -n "$tts_exe" ]]; then
  cp "$tts_exe" "$DEST/sherpa-onnx/"
else
  echo "warning: sherpa-onnx-offline-tts.exe not in archive; natural voices will be unavailable" >&2
fi
espeak_archive="${ESPEAK_ARCHIVE:-}"
if [[ -z "$espeak_archive" ]]; then
  espeak_archive="$WORK/espeak-ng-data.tar.bz2"
  download "https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/espeak-ng-data.tar.bz2" "$espeak_archive"
fi
mkdir -p "$WORK/espeak"
tar -xjf "$espeak_archive" -C "$WORK/espeak"
espeak_dir="$(dirname "$(find "$WORK/espeak" -type f -name phontab | head -n 1)")"
[[ -d "$espeak_dir" ]] || { echo "error: espeak-ng-data not found in archive" >&2; exit 1; }
rm -rf "$DEST/sherpa-onnx/espeak-ng-data"
cp -r "$espeak_dir" "$DEST/sherpa-onnx/espeak-ng-data"

echo "==> whisper.cpp"
whisper_archive="${WHISPER_ARCHIVE:-}"
if [[ -z "$whisper_archive" ]]; then
  url="$(resolve_asset "$WHISPER_REPO" "${WHISPER_VERSION:-latest}" "$WHISPER_ASSET_RE")"
  [[ -n "$url" ]] || { echo "error: no whisper.cpp Windows asset found" >&2; exit 1; }
  whisper_archive="$WORK/whisper.zip"
  download "$url" "$whisper_archive"
  WHISPER_URL="$url"
fi
extract_zip "$whisper_archive" "$WORK/whisper"
install_runner "$WORK/whisper" "whisper-cli.exe" "$DEST/whisper"
# whisper-server keeps a Whisper model loaded between phrases (127.0.0.1 only).
server_exe="$(find "$WORK/whisper" -type f -iname 'whisper-server.exe' | head -n 1)"
if [[ -n "$server_exe" ]]; then
  cp "$server_exe" "$DEST/whisper/"
else
  echo "warning: whisper-server.exe not in archive; Whisper will reload per phrase" >&2
fi

echo "==> Quick English speech model (Moonshine Base, MIT)"
# Pinned by checksum. Lets voice work right after install, and steps in on slow PCs.
QUICK_BASE="https://huggingface.co/csukuangfj/sherpa-onnx-moonshine-base-en-int8/resolve/main"
mkdir -p "$DEST/quick-english"
while read -r sum file; do
  download "$QUICK_BASE/$file" "$DEST/quick-english/$file"
  echo "$sum  $DEST/quick-english/$file" | sha256sum -c -
done <<'SUMS'
ffa630d395c5ccf76f5d4954be5b882df76aaf6491519ec01fd82ea7a3819fb2 preprocess.onnx
7e38770f776f2e5583a53b052936005df2ba5c833d7e09c2a5fd796b94bf73e2 encode.int8.onnx
c01f4b35093bcac20d352d23a75a539e772964579f9d024a90e5e6f09cae9987 uncached_decode.int8.onnx
2db74e51cedf64a8b1be3c8192e0bb5e4923af0e90bd9e87f8e8771873f8ea03 cached_decode.int8.onnx
1165c2aeb9f72f457a83be2d459a09054f27490acd9b41bd43794dfd25e296ea tokens.txt
29f60769d1779eb7e196d96b8d2dd471d0263cf8200c79e55c0c00183971ee1b LICENSE
SUMS

{
  echo "quick-english: $QUICK_BASE"
  echo "sherpa-onnx: ${SHERPA_URL:-$sherpa_archive}"
  echo "whisper.cpp: ${WHISPER_URL:-$whisper_archive}"
} > "$DEST/SOURCES.txt"

echo "==> bundled runtimes"
find "$DEST" -type f -not -name README.md | sort
