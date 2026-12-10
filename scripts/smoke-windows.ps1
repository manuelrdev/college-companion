$ErrorActionPreference = 'Stop'
$version = (Get-Content package.json | ConvertFrom-Json).version
$installers = @(Get-ChildItem 'src-tauri/target/x86_64-pc-windows-msvc/release/bundle/nsis/*-setup.exe')
if ($installers.Count -ne 1) { throw 'Expected exactly one Windows installer.' }
$directory = Join-Path $env:LOCALAPPDATA 'College Companion'
$executable = Join-Path $directory 'college-companion.exe'
function Install-App {
  $installer = Start-Process $installers[0].FullName -ArgumentList '/S' -PassThru -Wait
  if ($installer.ExitCode -ne 0) { throw "Installer failed: $($installer.ExitCode)" }
  if (!(Test-Path $executable)) { throw 'The canonical app was not installed.' }
  $installed = (Get-Item $executable).VersionInfo.ProductVersion
  if ($installed -ne $version) { throw "Installed version $installed differs from $version." }
}
function Start-And-Stop-App {
  # Enable loopback-only WebView2 diagnostics in this CI process, never in app config.
  $previousArguments = $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS
  $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = '--remote-debugging-address=127.0.0.1 --remote-debugging-port=9333'
  try { $app = Start-Process $executable -PassThru }
  finally { $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = $previousArguments }
  try {
    Start-Sleep -Seconds 12
    $app.Refresh()
    if ($app.HasExited) { throw "The installed app exited during startup: $($app.ExitCode)" }
    if ($app.MainWindowHandle -eq 0) { throw 'The installed app did not open its window.' }
    & node scripts/check-windows-webview.mjs
    if ($LASTEXITCODE -ne 0) { throw 'The installed Windows UI failed its native health check.' }
    Write-Host "Opened College Companion $version with a native window."
  } finally {
    if (!$app.HasExited) {
      $null = $app.CloseMainWindow()
      if (!$app.WaitForExit(10000)) { $app.Kill(); $app.WaitForExit() }
    }
  }
}
Install-App
Start-And-Stop-App
# Reinstall into the same directory and verify machine data is retained.
$support = Join-Path $env:APPDATA 'dev.manuelr.college-companion'
$settings = Join-Path $support 'settings.json'
$devicePath = Join-Path $support 'device.json'
if (!(Test-Path $devicePath)) { throw 'App startup did not create its device identity.' }
# Fresh onboarding creates the device identity before learner settings exist.
# Seed valid synthetic settings only on this disposable CI runner.
if (!(Test-Path $settings)) {
  $device = Get-Content $devicePath | ConvertFrom-Json
  @{ schemaVersion = 1; deviceId = $device.id; root = $null; classes = @(); activeClassId = $null; activeSemesterId = $null; selfStudy = $false } |
    ConvertTo-Json | Set-Content $settings -Encoding utf8
}
$before = (Get-FileHash $settings).Hash
$deviceBefore = (Get-FileHash $devicePath).Hash
Install-App
if ((Get-FileHash $settings).Hash -ne $before) { throw 'Replacement changed existing app settings.' }
Start-And-Stop-App
if ((Get-FileHash $settings).Hash -ne $before -or (Get-FileHash $devicePath).Hash -ne $deviceBefore) { throw 'Restart changed the existing settings or device identity.' }
if (@(Get-ChildItem $directory -Filter 'college-companion*.exe').Count -ne 1) { throw 'Multiple production executables remain.' }
Write-Host 'Verified Windows install, startup, replacement, restart, and settings preservation.'
