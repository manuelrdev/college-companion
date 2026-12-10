# Runs only against the disposable CI installation. Read the real production UI
# without enabling browser debugging or making any inference requests.
param([Parameter(Mandatory = $true)][int]$ProcessId)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
$deadline = (Get-Date).AddSeconds(30)
$labels = @()
do {
  $appProcess = Get-Process -Id $ProcessId -ErrorAction Stop
  $window = [System.Windows.Automation.AutomationElement]::FromHandle($appProcess.MainWindowHandle)
  if ($null -ne $window) {
    $elements = $window.FindAll(
      [System.Windows.Automation.TreeScope]::Subtree,
      [System.Windows.Automation.Condition]::TrueCondition
    )
    $labels = @(
      foreach ($element in $elements) {
        try {
          $name = $element.Current.Name
          if ($name) { $name }
        } catch [System.Windows.Automation.ElementNotAvailableException] { }
      }
    )
    $body = $labels -join "`n"
    if ($body -match 'Every learner has a story' -and $labels -contains 'Continue') {
      if ($body -match 'interface\s+preview|could not finish loading') {
        throw 'The installed interface reported a preview or startup error.'
      }
      Write-Host 'Verified rendered Windows onboarding and native bootstrap.'
      $syncButton = @($elements | Where-Object {
        $_.Current.ControlType -eq [System.Windows.Automation.ControlType]::Button -and
        $_.Current.Name -match '^Sync from other computer'
      }) | Select-Object -First 1
      if ($null -eq $syncButton) { throw 'The Windows welcome page has no sync setup button.' }
      $invoke = $syncButton.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern)
      $invoke.Invoke()
      $syncDeadline = (Get-Date).AddSeconds(15)
      do {
        Start-Sleep -Milliseconds 500
        $syncElements = $window.FindAll([System.Windows.Automation.TreeScope]::Subtree, [System.Windows.Automation.Condition]::TrueCondition)
        $syncLabels = @($syncElements | ForEach-Object { $_.Current.Name })
        $syncBody = $syncLabels -join "`n"
        if ($syncBody -match 'Setup code from your other computer' -and $syncLabels -contains 'Sync my library') {
          Write-Host 'Verified first-page Sync from other computer and setup-code form.'
          exit 0
        }
      } while ((Get-Date) -lt $syncDeadline)
      throw 'The Windows sync setup form did not open.'
    }
  }
  Start-Sleep -Milliseconds 750
} while ((Get-Date) -lt $deadline)
Write-Host ('Observed app labels: ' + (($labels | Select-Object -Unique -First 60) -join ' | '))
throw 'The installed app did not render the onboarding form.'
