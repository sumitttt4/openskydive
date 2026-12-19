param([switch]$Signed)
$ErrorActionPreference = "Stop"
if ($env:RUNNER_OS -ne "Windows" -or $env:GITHUB_ACTIONS -ne "true") {
  throw "Run on a disposable Windows Actions runner only"
}
$installer = Get-Item "bundle/nsis/*x64*setup.exe"
if (@($installer).Count -ne 1) { throw "Expected one x64 installer" }
$dir = Join-Path $env:RUNNER_TEMP ("OpenSkydive-" + [guid]::NewGuid())
$setup = Start-Process -FilePath $installer.FullName -ArgumentList "/S /D=$dir" -Wait -PassThru
if ($setup.ExitCode -ne 0) { throw "Installer exited with $($setup.ExitCode)" }
$exe = Join-Path $dir 'openskydive.exe'
foreach ($relative in @("openskydive.exe", "runtimes/sherpa-onnx/sherpa-onnx-offline.exe", "runtimes/sherpa-onnx/sherpa-onnx-offline-tts.exe", "runtimes/sherpa-onnx/espeak-ng-data/phontab", "runtimes/whisper/whisper-cli.exe", "runtimes/whisper/whisper-server.exe")) {
  if (!(Test-Path (Join-Path $dir $relative))) { Get-ChildItem $dir -Recurse; throw "Missing installed $relative" }
}
foreach ($rtDir in @("runtimes/sherpa-onnx", "runtimes/whisper")) {
  $dlls = Get-ChildItem (Join-Path $dir $rtDir) -Filter "*.dll" -ErrorAction SilentlyContinue
  if (@($dlls).Count -lt 1) { Get-ChildItem (Join-Path $dir $rtDir); throw "Missing bundled runtime DLLs in $rtDir" }
}
if ($Signed) {
  $publisher = Get-AuthenticodeSignature $installer.FullName
  $installed = Get-AuthenticodeSignature $exe
  if ($publisher.Status -ne 'Valid' -or $installed.Status -ne 'Valid' -or
      $installed.SignerCertificate.Subject -ne $publisher.SignerCertificate.Subject) {
    throw "Installed application publisher did not match the signed installer"
  }
  if ((Get-FileHash $exe).Hash -ne (Get-FileHash ./openskydive.exe).Hash) {
    throw "Installed executable differs from the verified build"
  }
}
$handler = (Get-Item 'HKCU:\Software\Classes\openskydive\shell\open\command').GetValue('')
if ($handler -ne ('"' + $exe + '" "%1"')) { throw 'Incorrect workflow protocol handler' }
$env:OPENSKYDIVE_SMOKE = [guid]::NewGuid().ToString()
$marker = Join-Path ([IO.Path]::GetTempPath()) "openskydive-$env:OPENSKYDIVE_SMOKE.ready"
$startup = [Diagnostics.Stopwatch]::StartNew()
$first = Start-Process -FilePath $exe -WorkingDirectory $dir -PassThru
try {
  $deadline = (Get-Date).AddSeconds(60)
  do {
    Start-Sleep -Milliseconds 100
    $first.Refresh()
    if ($first.HasExited) { throw "App exited early with code $($first.ExitCode)" }
    $ready = (Test-Path $marker) -and ((Get-Content $marker -Raw) -eq "$($first.Id)")
  } until ($ready -or (Get-Date) -gt $deadline)
  if (!$ready) {
    $catalog = [IO.Path]::ChangeExtension($marker, "catalog")
    if (Test-Path $catalog) { Write-Host "Models with a runtime: $(Get-Content $catalog)" }
    else { Write-Host "No model catalog signal" }
    throw "No dashboard readiness signal. Title $($first.MainWindowTitle), responding $($first.Responding)" }
  $startup.Stop()
  Write-Host "Installed launch to dashboard readiness (100 ms polling): $($startup.ElapsedMilliseconds) ms"
  Write-Host "Mission Control loaded settings and found a bundled runtime."
  $second = Start-Process -FilePath $exe -ArgumentList 'openskydive://workflows/launch-checklist' -WorkingDirectory $dir -PassThru
  if (!$second.WaitForExit(20000)) { throw "Second launch kept running" }
  if ($first.HasExited -or $second.ExitCode -ne 0) { throw "Single-instance test failed" }
  Write-Host "OK: second launch handed off to the original process."
} finally {
  if (!$first.HasExited) { Stop-Process -Id $first.Id -Force }
}
