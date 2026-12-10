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
      exit 0
    }
  }
  Start-Sleep -Milliseconds 750
} while ((Get-Date) -lt $deadline)
Write-Host ('Observed app labels: ' + (($labels | Select-Object -Unique -First 60) -join ' | '))
throw 'The installed app did not render the onboarding form.'
