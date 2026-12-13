$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true') { throw 'This install/upgrade test is restricted to disposable CI runners.' }
Remove-Item Env:\GH_TOKEN, Env:\GITHUB_TOKEN -ErrorAction SilentlyContinue
$version = (Get-Content package.json | ConvertFrom-Json).version
$installers = @(Get-ChildItem 'src-tauri/target/x86_64-pc-windows-msvc/release/bundle/nsis/*-setup.exe')
if ($installers.Count -ne 1) { throw 'Expected exactly one Windows installer.' }
$directory = Join-Path $env:LOCALAPPDATA 'College Companion'
$executable = Join-Path $directory 'college-companion.exe'
function Install-App([string]$Arguments = '/S') {
  # Start-Process -Wait also waits for descendants, including the app that /R
  # correctly restarts. Wait for the installer itself, with a bounded deadline.
  $installer = Start-Process $installers[0].FullName -ArgumentList $Arguments -PassThru
  if (!$installer.WaitForExit(180000)) { throw 'Installer did not finish within three minutes.' }
  if ($installer.ExitCode -ne 0) { throw "Installer failed: $($installer.ExitCode)" }
  if (!(Test-Path $executable)) { throw 'The canonical app was not installed.' }
  $installed = (Get-Item $executable).VersionInfo.ProductVersion
  if ($installed -ne $version) { throw "Installed version $installed differs from $version." }
}
function Start-And-Stop-App([string]$AppExecutable = $executable) {
  $app = Start-Process $AppExecutable -PassThru
  try {
    Start-Sleep -Seconds 12
    $app.Refresh()
    if ($app.HasExited) { throw "The installed app exited during startup: $($app.ExitCode)" }
    if ($app.MainWindowHandle -eq 0) { throw 'The installed app did not open its window.' }
    & "$env:SystemRoot/System32/WindowsPowerShell/v1.0/powershell.exe" -NoProfile -NonInteractive -Mta -File scripts/check-windows-ui.ps1 -ProcessId $app.Id
    if ($LASTEXITCODE -ne 0) { throw 'The installed Windows UI failed its native health check.' }
    Write-Host "Opened College Companion $((Get-Item $AppExecutable).VersionInfo.ProductVersion) with a native window."
  } finally {
    if (!$app.HasExited) {
      $null = $app.CloseMainWindow()
      if (!$app.WaitForExit(10000)) { $app.Kill(); $app.WaitForExit() }
    }
  }
}
# Install the prior signed release in a custom location, as a genuine legacy
# registration. Verify its immutable GitHub release digest before execution.
$previous = Join-Path $env:RUNNER_TEMP 'college-companion-previous/College-Companion_x64-setup.exe'
if ((Get-FileHash $previous -Algorithm SHA256).Hash.ToLowerInvariant() -ne 'c6156ee790b473b365972acf44ae00a6514ced217970683dde4bb7df86d5ba38') { throw 'Previous signed release digest mismatch.' }
$legacy = Join-Path $env:RUNNER_TEMP 'College Companion Legacy'
$legacyExe = Join-Path $legacy 'college-companion.exe'
$oldInstall = Start-Process $previous -ArgumentList "/S /D=$legacy" -PassThru -Wait
if ($oldInstall.ExitCode -ne 0 -or !(Test-Path $legacyExe)) { throw 'The prior release did not install in its custom location.' }
Write-Host "Legacy executable identity: $((Get-Item $legacyExe).VersionInfo.ProductName) / $((Get-Item $legacyExe).VersionInfo.CompanyName)"
Start-And-Stop-App $legacyExe
# Prepare an unregistered copy in a recognized older per-user program folder.
$portable = Join-Path $env:LOCALAPPDATA 'Programs/College Companion'
New-Item $portable -ItemType Directory -Force | Out-Null
Copy-Item $legacyExe (Join-Path $portable 'college-companion.exe')
$portableNote = Join-Path $portable 'keep-user-note.txt'
Set-Content $portableNote 'User files beside an old portable app must survive.'
$portableHash = (Get-FileHash $portableNote).Hash
# Bootstrap created a real independent device identity. Keep it and its settings.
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
$credentials = Join-Path $env:LOCALAPPDATA 'dev.manuelr.college-companion/credentials'
New-Item $credentials -ItemType Directory -Force | Out-Null
$sentinel = Join-Path $credentials 'installer-preservation-sentinel.bin'
[IO.File]::WriteAllBytes($sentinel, [byte[]](1, 2, 3, 127, 255))
$credentialBefore = (Get-FileHash $sentinel).Hash
# A same-named executable from another publisher must not be overwritten, and
# preflight failure must leave the registered old program installed.
New-Item $directory -ItemType Directory -Force | Out-Null
Copy-Item "$env:SystemRoot/System32/notepad.exe" $executable
$foreignBefore = (Get-FileHash $executable).Hash
$rejected = Start-Process $installers[0].FullName -ArgumentList '/S' -PassThru -Wait
if ($rejected.ExitCode -eq 0 -or !(Test-Path $legacyExe) -or (Get-FileHash $executable).Hash -ne $foreignBefore) { throw 'An unrecognized executable was replaced or preflight removed the old app.' }
Remove-Item $executable
# Running apps are never killed by cleanup, including silent installation.
$runningOld = Start-Process $legacyExe -PassThru
try {
  Start-Sleep -Seconds 8
  $blocked = Start-Process $installers[0].FullName -ArgumentList '/S' -PassThru -Wait
  $runningOld.Refresh()
  if ($blocked.ExitCode -eq 0 -or $runningOld.HasExited -or !(Test-Path $legacyExe)) { throw 'Setup terminated or removed a running app.' }
} finally {
  if (!$runningOld.HasExited) { $null = $runningOld.CloseMainWindow(); if (!$runningOld.WaitForExit(10000)) { $runningOld.Kill(); $runningOld.WaitForExit() } }
}
# Upgrade retires the registered custom-location version and the known portable
# executable while preserving every learner/credential sentinel.
Install-App
if (Test-Path $legacyExe) { throw 'The registered old executable remains.' }
if (Test-Path (Join-Path $portable 'college-companion.exe')) { throw 'The old portable executable remains.' }
if ((Get-FileHash $portableNote).Hash -ne $portableHash) { throw 'Cleanup removed a user file beside a portable copy.' }
if ((Get-FileHash $settings).Hash -ne $before) { throw 'Replacement changed existing app settings.' }
Start-And-Stop-App
# These are the exact passive update/restart flags used by the native updater;
# no manual installer client or additional install wizard is involved.
$loose = Join-Path $env:RUNNER_TEMP 'Loose College Companion'
New-Item $loose -ItemType Directory -Force | Out-Null
$looseExe = Join-Path $loose 'college-companion.exe'
Copy-Item $executable $looseExe
$looseNote = Join-Path $loose 'keep.txt'
Set-Content $looseNote 'Keep this file beside the old executable.'
$looseHash = (Get-FileHash $looseNote).Hash
$origin = [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($looseExe)).TrimEnd('=').Replace('+', '-').Replace('/', '_')
Install-App "/P /UPDATE /R /CCPREVIOUS=$origin"
if ((Test-Path $looseExe) -or (Get-FileHash $looseNote).Hash -ne $looseHash) { throw 'Portable origin cleanup failed or removed a user file.' }
$deadline = (Get-Date).AddSeconds(30)
do {
  $restarted = @(Get-Process college-companion -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $executable })
  if ($restarted.Count -gt 0) { break }
  Start-Sleep -Milliseconds 500
} while ((Get-Date) -lt $deadline)
if ($restarted.Count -ne 1) { throw 'The in-app update flags did not restart one canonical app.' }
$shell = New-Object -ComObject WScript.Shell
$shortcutPath = Join-Path ([Environment]::GetFolderPath([Environment+SpecialFolder]::Programs)) 'College Companion/College Companion.lnk'
if (!(Test-Path $shortcutPath) -or $shell.CreateShortcut($shortcutPath).TargetPath -ne $executable) { throw 'The Start menu shortcut does not target the canonical app.' }
$command = (Get-CimInstance Win32_Process -Filter "ProcessId = $($restarted[0].Id)").CommandLine
if ($command -match 'CCPREVIOUS') { throw 'Internal installer arguments leaked into the restarted app.' }
try {
  Start-Sleep -Seconds 10
  & "$env:SystemRoot/System32/WindowsPowerShell/v1.0/powershell.exe" -NoProfile -NonInteractive -Mta -File scripts/check-windows-ui.ps1 -ProcessId $restarted[0].Id
  if ($LASTEXITCODE -ne 0) { throw 'The restarted updater app failed the UI check.' }
} finally { $null = $restarted[0].CloseMainWindow(); if (!$restarted[0].WaitForExit(10000)) { $restarted[0].Kill(); $restarted[0].WaitForExit() } }
if ((Get-FileHash $settings).Hash -ne $before -or (Get-FileHash $devicePath).Hash -ne $deviceBefore) { throw 'Restart changed the existing settings or device identity.' }
if ((Get-FileHash $sentinel).Hash -ne $credentialBefore) { throw 'Upgrade changed device credentials.' }
if (@(Get-ChildItem $directory -Filter 'college-companion*.exe').Count -ne 1) { throw 'Multiple production executables remain.' }
Write-Host 'Verified Windows legacy uninstall, portable cleanup, running-app protection, passive update/restart, and data preservation.'
# Seed a synthetic learner library so the workspace (and Settings) opens, then
# press Check update. The app must stay open.
$library = Join-Path $env:RUNNER_TEMP 'Synthetic Library'
New-Item $library -ItemType Directory -Force | Out-Null
$now = (Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ')
$deviceId = (Get-Content $devicePath | ConvertFrom-Json).id
@{
  schemaVersion = 1; id = [guid]::NewGuid().ToString(); revisionId = [guid]::NewGuid().ToString(); parentRevisionIds = @()
  createdAt = $now; updatedAt = $now; writerDeviceId = $deviceId; name = 'CI Learner'; majorOrCourse = 'Testing'
  academicLevel = 'freshman'; learningPreferences = @{ explanationStyle = 'balanced'; depth = 'balanced'; quizStyle = 'mixed' }
} | ConvertTo-Json -Depth 5 | Set-Content (Join-Path $library 'profile.json') -Encoding utf8
$seeded = Get-Content $settings | ConvertFrom-Json
$seeded.root = $library
$seeded | ConvertTo-Json -Depth 5 | Set-Content $settings -Encoding utf8
$app = Start-Process $executable -PassThru
try {
  Start-Sleep -Seconds 10
  $app.Refresh()
  if ($app.HasExited) { throw "The app exited before the update check: $($app.ExitCode)" }
  & "$env:SystemRoot/System32/WindowsPowerShell/v1.0/powershell.exe" -NoProfile -NonInteractive -Mta -File scripts/check-windows-update.ps1 -ProcessId $app.Id
  if ($LASTEXITCODE -ne 0) { throw 'Check update closed or broke the Windows app.' }
  $app.Refresh()
  if ($app.HasExited) { throw "Check update closed the app: $($app.ExitCode)" }
} finally {
  if (!$app.HasExited) { $null = $app.CloseMainWindow(); if (!$app.WaitForExit(10000)) { $app.Kill(); $app.WaitForExit() } }
}
