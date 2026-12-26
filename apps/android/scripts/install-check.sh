#!/usr/bin/env bash
# Installs the release APK on a fresh emulator, opens it and starts its accessibility service.
# Usage: install-check.sh <api level> <apk>
set -euo pipefail
api=$1; apk=$2
pkg=live.openskydive.app
sdk=${ANDROID_HOME:?}
image="system-images;android-$api;google_apis;x86_64"
out=${OUT:-install-check}; mkdir -p "$out"
# The two tools disagree on the default folder, so name it.
export ANDROID_AVD_HOME=${RUNNER_TEMP:-/tmp}/avd; mkdir -p "$ANDROID_AVD_HOME"

yes 2>/dev/null | "$sdk/cmdline-tools/latest/bin/sdkmanager" --licenses >/dev/null || true
"$sdk/cmdline-tools/latest/bin/sdkmanager" emulator platform-tools "$image" >/dev/null
echo no | "$sdk/cmdline-tools/latest/bin/avdmanager" create avd -n check -k "$image" -d pixel_5 --force >/dev/null
"$sdk/emulator/emulator" -avd check -no-window -no-audio -no-boot-anim -no-snapshot \
  -gpu swiftshader_indirect -no-metrics >"$out/emulator.log" 2>&1 &
emulator=$!
adb() { timeout 90 "$sdk/platform-tools/adb" "$@"; }
trap 'adb logcat -d >"$out/logcat.txt" 2>/dev/null || true; adb emu kill >/dev/null 2>&1 || true' EXIT

for _ in $(seq 1 100); do
  [ "$(timeout 5 "$sdk/platform-tools/adb" shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = 1 ] && break
  kill -0 $emulator 2>/dev/null || { cat "$out/emulator.log"; echo "Emulator exited"; exit 1; }
  sleep 3
done
[ "$(adb shell getprop sys.boot_completed | tr -d '\r')" = 1 ] || { echo "Emulator did not start"; exit 1; }
adb shell wm dismiss-keyguard || true

echo "Installing on Android API $api"
adb install -r "$apk"
adb logcat -c
adb shell am start -W -n "$pkg/live.openskydive.MainActivity"
sleep 6
adb exec-out screencap -p >"$out/app.png"
adb shell pidof "$pkg" >/dev/null || { adb logcat -d -b crash; echo "App closed after opening"; exit 1; }

adb shell settings put secure enabled_accessibility_services "$pkg/live.openskydive.ControlService"
adb shell settings put secure accessibility_enabled 1
sleep 5
adb shell dumpsys accessibility >"$out/accessibility.txt"
grep -i "Bound services" -A3 "$out/accessibility.txt" | grep -q "OpenSkydive" || { cat "$out/accessibility.txt" | head -40; echo "Accessibility service did not start"; exit 1; }
if adb logcat -d -b crash | grep -q "$pkg"; then adb logcat -d -b crash; echo "App crashed"; exit 1; fi
echo "Installed, opened and connected on API $api"
