# Bundled speech runtimes

Release builds put the Windows speech runners here, and `tauri.conf.json` ships this folder
inside the installer (`<install dir>/runtimes/`):

- `sherpa-onnx/sherpa-onnx-offline.exe` + DLLs (including `sherpa-onnx-c-api.dll`): runs Parakeet TDT v3 (Apache 2.0, k2-fsa/sherpa-onnx). The app loads the C API once and keeps the model in memory; it needs the pinned v1.13.8.
- `sherpa-onnx/sherpa-onnx-offline-tts.exe` + `espeak-ng-data/`: speaks the natural Piper voices
  people download on the Voice page (espeak-ng data is GPL-3.0, shipped unmodified)
- `whisper/whisper-cli.exe`, `whisper/whisper-server.exe` + DLLs: runs Whisper models (MIT, ggml-org/whisper.cpp). The server keeps a model loaded on 127.0.0.1 between phrases.
- `quick-english/`: Moonshine Base speech model (MIT, Useful Sensors, converted by k2-fsa). Voice works with it right after
  install, and it answers for English when the chosen model is slow on the PC.

They are downloaded by `apps/desktop/scripts/fetch-runtimes.sh` in the release workflow and are
not committed. Without them the app still builds; dictation then reports the runtime as missing.
