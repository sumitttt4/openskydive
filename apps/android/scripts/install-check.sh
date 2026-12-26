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
# Google's assistant and keyboard pop up on slow emulators and take the typing.
sleep 10

echo "Installing on Android API $api"
adb install -r "$apk"
adb logcat -c
adb shell am start -W -n "$pkg/live.openskydive.MainActivity"
sleep 6
adb exec-out screencap -p >"$out/app.png"
adb shell pidof "$pkg" >/dev/null || { adb logcat -d -b crash; echo "App closed after opening"; exit 1; }

# Where the task box and Run button are. Read before the service starts: the dump turns services off.
for _ in 1 2 3 4 5; do
  adb shell uiautomator dump /sdcard/ui.xml 2>&1 | grep -q "dumped to" && break
  sleep 4
done
adb exec-out cat /sdcard/ui.xml >"$out/ui.xml"
centre() { grep -o "text=\"$1\"[^>]*bounds=\"[^\"]*\"" "$out/ui.xml" | head -1 | sed -E 's/.*\[([0-9]+),([0-9]+)\]\[([0-9]+),([0-9]+)\].*/\1 \2 \3 \4/' | awk '{print int(($1+$3)/2), int(($2+$4)/2)}'; }
box=$(centre "Or type a task"); go=$(centre "Run")
[ -n "$box" ] && [ -n "$go" ] || { echo "Home screen is missing the task box or Run"; exit 1; }
adb shell am start -W -n "$pkg/live.openskydive.MainActivity" --ez settings true >/dev/null
sleep 2
adb exec-out screencap -p >"$out/settings.png"
adb shell input keyevent BACK
sleep 1

adb shell settings put secure enabled_accessibility_services "$pkg/live.openskydive.ControlService"
adb shell settings put secure accessibility_enabled 1
sleep 5
adb shell dumpsys accessibility >"$out/accessibility.txt"
grep -i "Bound services" -A3 "$out/accessibility.txt" | grep -q "OpenSkydive" || { cat "$out/accessibility.txt" | head -40; echo "Accessibility service did not start"; exit 1; }

# Teach a routine by typing it, then run it. It only opens apps, so it needs no AI.
for noisy in com.google.android.googlequicksearchbox com.google.android.inputmethod.latin; do
  adb shell pm disable-user --user 0 $noisy >/dev/null 2>&1 || true
done
for keyboard in $(adb shell ime list -s | tr -d '\r'); do adb shell ime disable "$keyboard" >/dev/null 2>&1 || true; done
sleep 3
send() {
  adb shell am start -W -n "$pkg/live.openskydive.MainActivity" >/dev/null; sleep 2
  adb shell input tap $box; sleep 2
  for word in $1; do adb shell input text "$word%s"; sleep 1; done
  sleep 2
  # A keyboard that is still showing moves Run, so close it first.
  if adb shell dumpsys input_method | grep -q "mInputShown=true"; then
    adb shell input keyevent BACK; sleep 2
    # Android 16 can report a keyboard that isn't there, and Back then leaves the app. The text is kept.
    adb shell dumpsys activity activities | grep -m1 -E "ResumedActivity" | grep -q "$pkg" ||
      { adb shell am start -W -n "$pkg/live.openskydive.MainActivity" >/dev/null; sleep 2; }
  fi
  adb exec-out screencap -p >"$out/$2-typing.png"
  adb shell input tap $go
}
send "when I say good morning, open Contacts then Settings" routine
sleep 2; adb exec-out screencap -p >"$out/routine-saved.png"
send "good morning" run
sleep 1; adb exec-out screencap -p >"$out/routine-running.png"
for _ in $(seq 1 12); do
  sleep 2
  front=$(adb shell dumpsys activity activities | grep -m1 -E "topResumedActivity|mResumedActivity|ResumedActivity" || true)
  echo "$front" | grep -q "com.android.settings" && break
done
echo "In front after the routine: $front"
echo "$front" | grep -q "com.android.settings" || { echo "The routine did not open Settings"; exit 1; }

if adb logcat -d -b crash | grep -q "$pkg"; then adb logcat -d -b crash; echo "App crashed"; exit 1; fi
echo "Installed, opened and connected on API $api"
