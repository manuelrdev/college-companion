# Runs as the installing user. Never enumerate arbitrary folders or remove
# learner data. Only Windows registrations and explicit app locations are used.
param(
  [Parameter(Mandatory = $true)][string]$InstallDirectory,
  [Parameter(Mandatory = $true)][string]$Publisher,
  [string]$PreviousExecutableBase64 = ''
)
$ErrorActionPreference = 'Stop'
$product = 'College Companion'
$binary = 'college-companion.exe'
$bundleId = 'dev.manuelr.college-companion'

function Get-FullPath([string]$Value) {
  if (!$Value) { throw 'A local app installation path is invalid.' }
  $Value = $Value.Trim()
  if ($Value.StartsWith('"') -and $Value.EndsWith('"')) { $Value = $Value.Substring(1, $Value.Length - 2) }
  if ($Value.StartsWith('\\?\')) { $Value = $Value.Substring(4) }
  if (!$Value -or $Value -notmatch '^[A-Za-z]:[\\/]') { throw 'A local app installation path is invalid.' }
  $full = [IO.Path]::GetFullPath($Value)
  if ($full.Length -gt 3) { $full = $full.TrimEnd('\') }
  return $full
}
function Test-OwnedExecutable([string]$Path) {
  if (!(Test-Path -LiteralPath $Path -PathType Leaf)) { return $false }
  if ((Get-Item -LiteralPath $Path -Force).Attributes -band [IO.FileAttributes]::ReparsePoint) { return $false }
  $info = [Diagnostics.FileVersionInfo]::GetVersionInfo($Path)
  return (($info.ProductName -in @($product, 'college-companion') -or $info.FileDescription -eq $product) -and $info.CompanyName -eq $Publisher)
}
function Test-SafeProgramDirectory([string]$Root, [switch]$ExecutableOnly) {
  $full = Get-FullPath $Root
  if (!$ExecutableOnly) {
    $protectedFolders = @(
      [IO.Path]::GetPathRoot($full), $env:USERPROFILE, $env:APPDATA,
      $env:LOCALAPPDATA, $env:ProgramFiles, ${env:ProgramFiles(x86)},
      $env:ProgramW6432, $env:SystemRoot, $env:TEMP,
      [Environment]::GetFolderPath([Environment+SpecialFolder]::DesktopDirectory),
      [Environment]::GetFolderPath([Environment+SpecialFolder]::MyDocuments),
      (Join-Path $env:USERPROFILE 'Downloads')
    )
    foreach ($protected in $protectedFolders) {
      if ($protected -and $full -eq (Get-FullPath $protected)) { throw 'An old installation points to a system or user-data folder. Nothing was removed.' }
    }
  }
  if ((Test-Path -LiteralPath (Join-Path $full 'profile.json')) -or (Test-Path -LiteralPath (Join-Path $full 'library.json'))) {
    throw 'An old program folder contains a learner library. Keep that library separate before replacing the app. Nothing was removed.'
  }
  $directory = [IO.DirectoryInfo]::new($full)
  while ($null -ne $directory) {
    if ($directory.Exists -and ($directory.Attributes -band [IO.FileAttributes]::ReparsePoint)) { throw 'An old installation uses a folder link. Use its original location before upgrading. Nothing was removed.' }
    $directory = $directory.Parent
  }
  return $full
}
function Get-RegisteredInstallations {
  $found = @()
  foreach ($hive in @([Microsoft.Win32.RegistryHive]::CurrentUser, [Microsoft.Win32.RegistryHive]::LocalMachine)) {
    foreach ($view in @([Microsoft.Win32.RegistryView]::Registry64, [Microsoft.Win32.RegistryView]::Registry32)) {
      $base = [Microsoft.Win32.RegistryKey]::OpenBaseKey($hive, $view)
      try {
        $parent = $base.OpenSubKey('Software\Microsoft\Windows\CurrentVersion\Uninstall')
        if ($null -eq $parent) { continue }
        try {
          foreach ($name in $parent.GetSubKeyNames()) {
            $entry = $parent.OpenSubKey($name)
            if ($null -eq $entry) { continue }
            try {
              if ($entry.GetValue('DisplayName') -notmatch '^College Companion(?: \d+\.\d+(?:\.\d+)?)?$' -or $entry.GetValue('Publisher') -ne $Publisher) { continue }
              $location = [string]$entry.GetValue('InstallLocation')
              if (!$location) {
                $command = [string]$entry.GetValue('UninstallString')
                if ($command -match '^"([^"\r\n]+\\uninstall\.exe)"(?:\s|$)') { $location = [IO.Path]::GetDirectoryName($Matches[1]) }
              }
              if (!$location) {
                $icon = [string]$entry.GetValue('DisplayIcon')
                if ($icon -match '^"?([^"\r\n]+\\college-companion\.exe)"?(?:,\d+)?$') { $location = [IO.Path]::GetDirectoryName($Matches[1]) }
              }
              if (!$location) { continue }
              $root = Test-SafeProgramDirectory $location
              $main = Join-Path $root $binary
              if (!(Test-OwnedExecutable $main)) {
                if (Test-Path -LiteralPath $main) { throw 'An existing registration points to an unrecognized program. Nothing was removed.' }
                continue
              }
              $msi = [int]$entry.GetValue('WindowsInstaller', 0) -eq 1
              if ($msi -and $name -notmatch '^\{[0-9a-fA-F-]{36}\}$') { throw 'An old Windows Installer registration is invalid.' }
              $found += [pscustomobject]@{ Root = $root; Main = $main; Msi = $msi; ProductCode = $name; Machine = ($hive -eq [Microsoft.Win32.RegistryHive]::LocalMachine) }
            } finally { $entry.Dispose() }
          }
        } finally { $parent.Dispose() }
      } finally { $base.Dispose() }
    }
  }
  return @($found | Sort-Object Root -Unique)
}
function Assert-NoRunningApp([string[]]$Executables) {
  if ($Executables.Count -eq 0) { return }
  $deadline = [DateTime]::UtcNow.AddSeconds(10)
  do {
    # Exact paths only. Never terminate a reply or use a process-name kill.
    $processes = @(Get-CimInstance Win32_Process -Filter "Name = 'college-companion.exe'")
    if (@($processes | Where-Object { !$_.ExecutablePath }).Count -gt 0) { throw 'Close College Companion in other Windows sessions before replacing it. Setup cannot verify that those processes are idle.' }
    $running = @($processes | Where-Object {
      $_.ExecutablePath -and $Executables -contains $_.ExecutablePath
    })
    if ($running.Count -eq 0) { return }
    Start-Sleep -Milliseconds 250
  } while ([DateTime]::UtcNow -lt $deadline)
  throw 'Finish or stop any active reply, then close College Companion and run setup again. Setup did not terminate the app.'
}
function Remove-EmptyProgramDirectory([string]$Root) {
  if ((Test-Path -LiteralPath $Root -PathType Container) -and @(Get-ChildItem -LiteralPath $Root -Force).Count -eq 0) { [IO.Directory]::Delete($Root, $false) }
}
function Update-OwnedShortcuts([string[]]$Executables, [string]$Destination) {
  $programs = [Environment]::GetFolderPath([Environment+SpecialFolder]::Programs)
  $desktop = [Environment]::GetFolderPath([Environment+SpecialFolder]::DesktopDirectory)
  $paths = @((Join-Path $programs 'College Companion\College Companion.lnk'), (Join-Path $programs 'College Companion.lnk'), (Join-Path $desktop 'College Companion.lnk'))
  $shell = New-Object -ComObject WScript.Shell
  try {
    foreach ($path in $paths) {
      if (!(Test-Path -LiteralPath $path)) { continue }
      $link = $shell.CreateShortcut($path)
      try {
        if ($Executables -contains $link.TargetPath) {
          $link.TargetPath = Join-Path $Destination $binary
          $link.WorkingDirectory = $Destination
          $link.IconLocation = "$(Join-Path $Destination $binary),0"
          $link.Save()
        }
      } finally { [Runtime.InteropServices.Marshal]::ReleaseComObject($link) | Out-Null }
    }
  } finally { [Runtime.InteropServices.Marshal]::ReleaseComObject($shell) | Out-Null }
}
function Invoke-PreviousUninstaller($Entry) {
  $arguments = if ($Entry.Msi) { "/x $($Entry.ProductCode) /qn /norestart" } else { "/S /UPDATE _?=$($Entry.Root)" }
  $file = if ($Entry.Msi) { Join-Path $env:SystemRoot 'System32\msiexec.exe' } else { Join-Path $Entry.Root 'uninstall.exe' }
  if (!(Test-Path -LiteralPath $file -PathType Leaf)) { throw 'The previous uninstaller is missing. Repair or remove the old app through Windows Settings, then retry. Learner data was not removed.' }
  $identity = [Security.Principal.WindowsIdentity]::GetCurrent()
  try { $admin = [Security.Principal.WindowsPrincipal]::new($identity).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator) }
  finally { $identity.Dispose() }
  if ($Entry.Machine -and !$admin) {
    # Only removing a verified older all-user app requires Windows UAC consent.
    $process = Start-Process -FilePath $file -ArgumentList $arguments -Verb RunAs -PassThru -Wait
  } else {
    $process = Start-Process -FilePath $file -ArgumentList $arguments -PassThru -Wait
  }
  if ($process.ExitCode -ne 0 -or (Test-Path -LiteralPath $Entry.Main)) { throw 'The old program could not be uninstalled. Close the app or restart Windows, then retry. Learner data is preserved.' }
  if (!$Entry.Msi) {
    # _?= runs the old uninstaller in place; delete only that known leftover.
    Remove-Item -LiteralPath $file -Force -ErrorAction SilentlyContinue
    Remove-EmptyProgramDirectory $Entry.Root
  }
}
# Older uninstallers (for example 0.7.2) could remove %APPDATA%\<bundle id> even
# during an upgrade. Copy it aside first. Regenerable sync object caches are skipped.
function Backup-AppData {
  if (!$env:APPDATA) { return $null }
  $source = Join-Path $env:APPDATA $bundleId
  if (!(Test-Path -LiteralPath $source -PathType Container)) { return $null }
  if ((Get-Item -LiteralPath $source -Force).Attributes -band [IO.FileAttributes]::ReparsePoint) { return $null }
  $target = Join-Path ([IO.Path]::GetTempPath()) ("college-companion-appdata-" + [guid]::NewGuid().ToString('N'))
  $null = New-Item -ItemType Directory -Path $target
  $prefix = (Get-FullPath $source).Length + 1
  foreach ($file in Get-ChildItem -LiteralPath $source -Recurse -File -Force) {
    $relative = $file.FullName.Substring($prefix)
    if ($relative -match '(^|\\)(objects|cache)(\\|$)') { continue }
    $destination = Join-Path $target $relative
    $null = New-Item -ItemType Directory -Force -Path ([IO.Path]::GetDirectoryName($destination))
    Copy-Item -LiteralPath $file.FullName -Destination $destination -Force
  }
  return [pscustomobject]@{ Source = $source; Backup = $target }
}
# Restores only files that are now missing, and only when settings.json was removed.
function Restore-AppData($Saved) {
  if ($null -eq $Saved) { return $false }
  if (Test-Path -LiteralPath (Join-Path $Saved.Source 'settings.json') -PathType Leaf) { return $false }
  if (!(Test-Path -LiteralPath (Join-Path $Saved.Backup 'settings.json') -PathType Leaf)) { return $false }
  $prefix = (Get-FullPath $Saved.Backup).Length + 1
  foreach ($file in Get-ChildItem -LiteralPath $Saved.Backup -Recurse -File -Force) {
    $destination = Join-Path $Saved.Source $file.FullName.Substring($prefix)
    if (Test-Path -LiteralPath $destination) { continue }
    $null = New-Item -ItemType Directory -Force -Path ([IO.Path]::GetDirectoryName($destination))
    Copy-Item -LiteralPath $file.FullName -Destination $destination
  }
  if (!(Test-Path -LiteralPath (Join-Path $Saved.Source 'settings.json') -PathType Leaf)) { throw "Local settings could not be restored after removing the old app. A copy is kept at $($Saved.Backup)." }
  return $true
}
function Invoke-InstallationCleanup {
  $canonical = Get-FullPath (Join-Path $env:LOCALAPPDATA $product)
  if ((Get-FullPath $InstallDirectory) -ne $canonical) { throw 'Setup must install in the canonical per-user College Companion folder.' }
  $registered = @(Get-RegisteredInstallations)
  $roots = @($canonical, (Join-Path $env:LOCALAPPDATA 'Programs\College Companion'))
  foreach ($parent in @($env:ProgramW6432, $env:ProgramFiles, ${env:ProgramFiles(x86)})) { if ($parent) { $roots += Join-Path $parent $product } }
  $portable = @()
  foreach ($root in ($roots | Sort-Object -Unique)) {
    $main = Join-Path $root $binary
    if (Test-OwnedExecutable $main) {
      $safe = Test-SafeProgramDirectory $root -ExecutableOnly
      if ($registered.Root -notcontains $safe) { $portable += $main }
    } elseif (Test-Path -LiteralPath $main) { throw 'The destination contains an unrecognized executable. Nothing was replaced.' }
  }
  if ($PreviousExecutableBase64) {
    $encoded = $PreviousExecutableBase64.Replace('-', '+').Replace('_', '/')
    $encoded = $encoded.PadRight($encoded.Length + ((4 - $encoded.Length % 4) % 4), '=')
    $previous = [Text.UTF8Encoding]::new($false, $true).GetString([Convert]::FromBase64String($encoded))
    $previous = Get-FullPath $previous
    if ([IO.Path]::GetFileName($previous) -ne $binary -or !(Test-OwnedExecutable $previous)) { throw 'The previous app location could not be verified.' }
    $null = Test-SafeProgramDirectory ([IO.Path]::GetDirectoryName($previous)) -ExecutableOnly
    if ($registered.Main -notcontains $previous) { $portable += $previous }
  }
  $all = @($registered | ForEach-Object { $_.Main }) + @($portable)
  Assert-NoRunningApp $all
  Update-OwnedShortcuts $all $canonical
  # Complete discovery and safety checks before removing any program files.
  $saved = if ($registered.Count -gt 0) { Backup-AppData } else { $null }
  try {
    foreach ($entry in $registered) { Invoke-PreviousUninstaller $entry }
  } finally {
    $restored = Restore-AppData $saved
  }
  if ($null -ne $saved) {
    Remove-Item -LiteralPath $saved.Backup -Recurse -Force -ErrorAction SilentlyContinue
    if ($restored) { Write-Output 'Restored local settings removed by an older uninstaller.' }
  }
  foreach ($file in ($portable | Sort-Object -Unique)) {
    # An unregistered copy has no trusted resource inventory. Remove its verified
    # main executable only, leaving all surrounding user files untouched.
    Remove-Item -LiteralPath $file -Force
  }
  Write-Output 'Previous College Companion program versions retired; learner data and credentials preserved.'
}
if ($MyInvocation.InvocationName -ne '.') {
  try { Invoke-InstallationCleanup; exit 0 }
  catch { Write-Output $_.Exception.Message; exit 1 }
}
