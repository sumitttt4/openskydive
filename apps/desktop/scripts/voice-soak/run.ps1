$ErrorActionPreference = 'Stop'
if ($env:RUNNER_OS -ne 'Windows' -or $env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted') {
  throw 'Only run in a disposable hosted Windows Actions VM'
}

# Build an isolated WebView2 test app. Never publish this executable.
$index = [IO.File]::ReadAllText("$PWD/index.html")
try {
  [IO.File]::WriteAllText("$PWD/index.html", $index.Replace('/src/main.tsx','/scripts/voice-soak/session.tsx'))
  npx --no-install tauri build --no-bundle --features voice-soak
  if ($LASTEXITCODE) { throw 'Test build failed' }
} finally {
  [IO.File]::WriteAllText("$PWD/index.html",$index)
}
$release = "$PWD/src-tauri/target/release"
if (!(Test-Path "$release/runtimes/quick-english/encode.int8.onnx")) {
  Copy-Item -Path "$PWD/src-tauri/runtimes" -Destination "$release" -Recurse -Force
}
$env:OPENSKYDIVE_SOAK_ID = [guid]::NewGuid().ToString()
$log = Join-Path ([IO.Path]::GetTempPath()) "openskydive-$env:OPENSKYDIVE_SOAK_ID.jsonl"
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = '--autoplay-policy=no-user-gesture-required'
$app = Start-Process "$release/openskydive.exe" -WorkingDirectory $release -PassThru
$clock = [Diagnostics.Stopwatch]::StartNew()
$count = 0
$hidden = $false
$windows = @()
try {
  while ($clock.Elapsed.TotalSeconds -lt 1950) {
    Start-Sleep -Seconds 2
    $app.Refresh()
    if ($app.HasExited) { throw "App exited ($($app.ExitCode))" }
    if ($clock.Elapsed.TotalSeconds -gt 90 -and !$count) { throw 'No WebView2 progress' }
    if (!(Test-Path $log)) { continue }
    $lines = @(Get-Content $log)
    if ($lines.Count -le $count) { continue }
    $count = $lines.Count
    $report = $lines[-1] | ConvertFrom-Json
    Write-Host $lines[-1]
    if ($report.error) { throw 'Test page initialization failed' }
    if ($report.done) { break }
    if (!$hidden -and $report.frames -gt 0) {
      $hidden = $app.CloseMainWindow()
      Write-Host "Sent close-to-tray request: $hidden"
      foreach ($file in @('notepad.exe','mspaint.exe')) {
        if (Get-Command $file -ErrorAction SilentlyContinue) {
          $windows += Start-Process $file -PassThru
        }
      }
    }
    if ($windows.Count -gt 0) {
      $target = $windows[$count % $windows.Count]
      $target.Refresh()
      if (!$target.HasExited) {
        $shell = New-Object -ComObject WScript.Shell
        Write-Host "Switching to $($target.ProcessName): $($shell.AppActivate($target.Id))"
      }
    }
  }
  if (!$hidden -or !$report.done -or $report.seconds -lt 1800 -or $report.frames -lt 89100 -or
      $report.starts -ne 1 -or $report.stops -ne 1 -or $report.retries -or $report.maxGapMs -ge 4000 -or
      $report.issued -ne 30 -or $report.background -ne 30 -or $report.accepted -ne 30 -or
      $report.wrong -or $report.missed -or $report.duplicates -or $report.p95Ms -ge 1000) {
    throw 'One or more listening, recognition or draft timing targets failed. Review the counters.'
  }
} finally {
  if (!$app.HasExited) { $app.Kill() }
  foreach ($process in $windows) { if (!$process.HasExited) { $process.Kill() } }
  if (Test-Path $log) { Copy-Item $log "$env:RUNNER_TEMP/standby-report.jsonl" }
}
