# Bundled speech runtimes

Release builds put the Windows speech runners here, and `tauri.conf.json` ships this folder
inside the installer (`<install dir>/runtimes/`):

- `sherpa-onnx/sherpa-onnx-offline.exe` + DLLs: runs Parakeet TDT v3 (Apache 2.0, k2-fsa/sherpa-onnx)
- `whisper/whisper-cli.exe` + DLLs: runs Whisper models (MIT, ggml-org/whisper.cpp)

They are downloaded by `apps/desktop/scripts/fetch-runtimes.sh` in the release workflow and are
not committed. Without them the app still builds; dictation then reports the runtime as missing.
