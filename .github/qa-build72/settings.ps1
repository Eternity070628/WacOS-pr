. "$PSScriptRoot\desktop.ps1"
$ErrorActionPreference='Stop'
Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes
$a=[Windows.Automation.AutomationElement]
$scope=[Windows.Automation.TreeScope]::Descendants
$ct=[Windows.Automation.ControlType]
$trueCondition=[Windows.Automation.Condition]::TrueCondition
function Elements($root,$type) {
    $condition=New-Object Windows.Automation.PropertyCondition($a::ControlTypeProperty,$type)
    foreach ($e in $root.FindAll($scope,$condition)) { $e }
}
function SettingsRoot {
    $w=Wait-Window {$_.Visible -and $_.Title -in @('Settings','设置') -and $_.Rect.Width -gt 300} 18
    if (!$w) {return}
    [pscustomobject]@{Win=$w; Root=$a::FromHandle($w.Hwnd)}
}
function MenuItems {
    try {
        $items=@(Elements $a::RootElement $ct::MenuItem | Where-Object {
            $_.Current.Name -match '^(Language options|Move up|Move down|Remove|Modify|Uninstall|More options|Advanced options|语言选项|上移|下移|移除|修改|卸载|高级选项)$' -and !$_.Current.IsOffscreen
        } | ForEach-Object {
            $r=$_.Current.BoundingRectangle
            if ($r.Width -gt 0 -and $r.Height -gt 0 -and $r.X -ge 0 -and $r.Y -ge 0) {
                [pscustomobject]@{Name=$_.Current.Name;Class=$_.Current.ClassName;PID=$_.Current.ProcessId;X=[int]$r.X;Y=[int]$r.Y}
            }
        })
        return ,$items
    } catch { Write-Host "UIA menu enumeration: $_";return ,@() }
}
function TestSettings([string]$mode, [string]$uri) {
    Start-Process $uri
    Start-Sleep -Seconds 3
    $s=SettingsRoot
    if (!$s) {Write-Host "$mode $uri settings unavailable";return}
    Report-Window "$mode $uri" $s.Win
    [void][WacWin]::Focus($s.Win.Hwnd)
    $options=@()
    for ($i=0;$i -lt 7;$i++) {
        $options=@(Elements $s.Root $ct::Button | Where-Object {
            $n=$_.Current.Name; $id=$_.Current.AutomationId
            !$_.Current.IsOffscreen -and ($n -match '^(More options|More actions|更多选项)(\b|$)' -or ($id -match 'MoreOptions|MoreActions|MoreButton|Ellipsis'))
        })
        if ($options.Count) {break}
        Start-Sleep -Seconds 1
    }
    if (!$options.Count) {
        $list=@(Elements $s.Root $ct::Button | Where-Object {!$_.Current.IsOffscreen} | Select-Object -First 70 | ForEach-Object {"$($_.Current.Name) ($($_.Current.AutomationId))"})
        Write-Host "$mode $uri menu trigger unavailable; buttons=$($list -join ' | ')"
        try {Clip-Screenshot "$mode-settings-no-trigger" ([WacWin]::Screen($s.Win.Hwnd).Screen) | Out-Null} catch {}
        return
    }
    foreach ($o in $options | Select-Object -First 2) {
        try {
            $r=$o.Current.BoundingRectangle
            $x=[int]($r.X+$r.Width/2)
            $y=[int]($r.Y+$r.Height/2)
            if ($r.Width -le 0 -or $r.Height -le 0) {continue}
            Write-Host "$mode $uri click $($o.Current.Name) id=$($o.Current.AutomationId) center=$x,$y root=$(([WacWin]::RootAt($x,$y)).Class)"
            [WacWin]::Click($x,$y)
            $scores=@()
            foreach ($delay in 100,220,700) {
               Start-Sleep -Milliseconds $delay
               $hits=@(MenuItems)
               $pop=@([WacWin]::All() | Where-Object {$_.Visible -and $_.Class -match 'Popup|Flyout|MenuVidro|CtxMenu|MacMenu'})
               $names=($hits | ForEach-Object {"$($_.Name)/$($_.PID)"}) -join ','
               $popupNames=($pop | Where-Object {$_.Rect.Left -gt -10000} | ForEach-Object {"$($_.Class)/$($_.Pid)/$($_.Rect)"}) -join ';'
               $scores+=($hits.Count)
               Write-Host "$mode $uri after $delay ms native=$($hits.Count) items=$names popups=$popupNames"
            }
            try {
               $safe=$uri.Replace(':','-')
               Clip-Screenshot "$mode-$safe-$x-$y" ([WacWin]::Screen($s.Win.Hwnd).Screen) | Out-Null
            } catch {}
            [WacWin]::Tap(27)
            Start-Sleep -Milliseconds 250
        } catch {Write-Host "$mode $uri retry diagnostic: $_"}
    }
}
try {
    foreach ($uri in 'ms-settings:regionlanguage','ms-settings:appsfeatures') {TestSettings 'native' $uri}
    Set-ShellSettings @('menus_mac=1','menus_uia=1','barra_mac_propria=1','cantos_dwm=1','janelas_mac=1','liquid_glass=1','golden_gate=1','menu_vidro=1','vidro_real=1','modo_leve=0')
    $w=Start-Shell
    foreach ($uri in 'ms-settings:regionlanguage','ms-settings:appsfeatures') {TestSettings 'build72' $uri}
} finally {
    Stop-Shell
    $log=Join-Path $env:WA_QA_BIN 'shell.log'
    if (Test-Path -LiteralPath $log) {Get-Content -LiteralPath $log | Select-String 'menus_uia|SystemSettings|flyout|popup|erro:' | Select-Object -Last 50 | Write-Host}
}