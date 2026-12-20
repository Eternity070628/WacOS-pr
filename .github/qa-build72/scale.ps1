$ErrorActionPreference='Stop'
Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes
Add-Type -Path "$PSScriptRoot\WacWin.cs"
[void][WacWin]::SetThreadDpiAwarenessContext([IntPtr](-4))
$A=[Windows.Automation.AutomationElement]
$T=[Windows.Automation.TreeScope]
$all=[Windows.Automation.Condition]::TrueCondition
$scope=[Windows.Automation.TreeScope]::Descendants
Start-Process 'ms-settings:display'
$stop=[DateTime]::UtcNow.AddSeconds(20)
$win=$null
do {
    $win=[WacWin]::All() | Where-Object {$_.Visible -and $_.Title -eq 'Settings'} | Select-Object -First 1
    if (!$win) { Start-Sleep -Milliseconds 500 }
} until ($win -or [DateTime]::UtcNow -ge $stop)
if (!$win) {Write-Host 'Display Settings unavailable on this VM';exit 0}
$root=[Windows.Automation.AutomationElement]::FromHandle($win.Hwnd)
Write-Host "Display Settings window before scale change $win"
function Elements($owner,[string]$type) {
    $cond=New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::ControlTypeProperty,([Windows.Automation.ControlType]::$type))
    $owner.FindAll($scope,$cond)
}
try {
    for ($i=0;$i -lt 6;$i++) {
        $combos=@(Elements $root ComboBox)
        if ($combos) {break}
        Start-Sleep -Seconds 1
    }
    foreach ($c in $combos) {Write-Host "Display combo name='$($c.Current.Name)' id='$($c.Current.AutomationId)'"}
    $scale=$combos | Where-Object {$_.Current.AutomationId -match 'Scale|Scaling' -or $_.Current.Name -match '^(Scale|\d+\s*%)'} | Select-Object -First 1
    if (!$scale) { Write-Host 'No display scale combo for this virtual monitor'; exit 0 }
    $expand=$scale.GetCurrentPattern([Windows.Automation.ExpandCollapsePattern]::Pattern)
    $expand.Expand()
    Start-Sleep -Milliseconds 650
    $items=@(Elements $root ListItem)
    $select=$items | Where-Object {$_.Current.Name -match '^150\s*%'} | Select-Object -First 1
    if (!$select) {
        $items=@(Elements ([Windows.Automation.AutomationElement]::RootElement) ListItem)
        $select=$items | Where-Object {$_.Current.Name -match '^150\s*%' -and !$_.Current.IsOffscreen} | Select-Object -First 1
    }
    if ($select) {
        $rect=$select.Current.BoundingRectangle
        [WacWin]::Click([int]($rect.Left+$rect.Width/2),[int]($rect.Top+$rect.Height/2))
        Start-Sleep -Seconds 4
        Write-Host "Display Settings after 150% choice $([WacWin]::Read($win.Hwnd))"
    } else {Write-Host "150% option unavailable. Visible options: $($items.Current.Name -join ',')"}
} catch {Write-Host "Display scale could not be changed: $_"} finally {[WacWin]::Close($win.Hwnd)}
