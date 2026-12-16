# Runs only against the disposable CI installation. Opens Settings, presses
# Check update, and fails if the app process exits (regression: the update
# command once overflowed the Windows UI-thread stack and closed the app).
param([Parameter(Mandatory = $true)][int]$ProcessId)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
function Get-Window {
  $appProcess = Get-Process -Id $ProcessId -ErrorAction SilentlyContinue
  if ($null -eq $appProcess) { throw 'The app exited.' }
  return [System.Windows.Automation.AutomationElement]::FromHandle($appProcess.MainWindowHandle)
}
function Find-Button([string]$Pattern, [int]$Seconds) {
  $deadline = (Get-Date).AddSeconds($Seconds)
  $labels = @()
  do {
    $window = Get-Window
    if ($null -ne $window) {
      $elements = $window.FindAll([System.Windows.Automation.TreeScope]::Subtree, [System.Windows.Automation.Condition]::TrueCondition)
      $labels = @(foreach ($e in $elements) { try { $e.Current.Name } catch [System.Windows.Automation.ElementNotAvailableException] { } })
      $button = @($elements | Where-Object {
        try { $_.Current.ControlType -eq [System.Windows.Automation.ControlType]::Button -and $_.Current.Name -match $Pattern -and $_.Current.IsEnabled } catch { $false }
      }) | Select-Object -First 1
      if ($null -ne $button) { return $button }
    }
    Start-Sleep -Milliseconds 500
  } while ((Get-Date) -lt $deadline)
  Write-Host ('Observed app labels: ' + (($labels | Where-Object { $_ } | Select-Object -Unique -First 60) -join ' | '))
  throw "No enabled button matching '$Pattern' appeared."
}
$settings = Find-Button '^\s*Settings' 40
$settings.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
$check = Find-Button 'Check update' 20
$check.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
Write-Host 'Pressed Check update.'
# The check reads the public release over HTTPS and reports a result or an error.
# Either is fine; the app must stay open and render an outcome.
$deadline = (Get-Date).AddSeconds(60)
do {
  Start-Sleep -Milliseconds 750
  $window = Get-Window
  if ($null -eq $window) { continue }
  $elements = $window.FindAll([System.Windows.Automation.TreeScope]::Subtree, [System.Windows.Automation.Condition]::TrueCondition)
  $body = @(foreach ($e in $elements) { try { $e.Current.Name } catch [System.Windows.Automation.ElementNotAvailableException] { } }) -join "`n"
  if ($body -match 'up to date|Update & restart|Could not reach GitHub|limiting update checks|timed out|release is incomplete') {
    Start-Sleep -Seconds 3
    $null = Get-Window
    Write-Host 'Verified Check update keeps the Windows app open and reports a result.'
    exit 0
  }
} while ((Get-Date) -lt $deadline)
$null = Get-Window
throw 'Check update did not report a result within 60 seconds.'
