. "$PSScriptRoot\desktop.ps1"
$ErrorActionPreference='Stop'
$qa=$env:WA_QA_HOME
$braveZip=Join-Path $qa 'brave.zip'
curl.exe -fLsS --retry 2 --max-time 160 -o $braveZip 'https://github.com/brave/brave-browser/releases/download/v1.101.67/brave-v1.101.67-win32-x64.zip'
if ($LASTEXITCODE -or (Get-FileHash -LiteralPath $braveZip).Hash.ToLowerInvariant() -ne '2de16e60f531ef9179bb465809e444cfc97047dd220ec19767303233d607d4d0') {throw 'Brave release could not be verified'}
$braveRoot=Join-Path $qa 'brave'
Expand-Archive -LiteralPath $braveZip -DestinationPath $braveRoot
$brave=(Get-ChildItem -LiteralPath $braveRoot -Recurse -Filter brave.exe | Select-Object -First 1).FullName
$edge=@("$env:ProgramFiles\Microsoft\Edge\Application\msedge.exe", "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe") | Where-Object {Test-Path -LiteralPath $_} | Select-Object -First 1
if (!$brave -or !$edge) {throw 'Missing browser executable'}
Write-Host "Brave version $((Get-Item $brave).VersionInfo.ProductVersion); Edge version $((Get-Item $edge).VersionInfo.ProductVersion)"
Set-ShellSettings @('seletor_mac=1','seletor_jogos=1','janelas_mac=1','barra_mac_propria=1','dock_pulo_mac=1','pulo_notificacao=1','animar_abertura=1','liquid_glass=1')

$cfg=Join-Path $env:APPDATA 'Shell'
$profiles=Join-Path $qa 'edge-profile'
$shortcut=Join-Path $qa 'Microsoft Edge.lnk'
$com=New-Object -ComObject WScript.Shell
$link=$com.CreateShortcut($shortcut)
$link.TargetPath=$edge
$link.Arguments="--no-first-run --disable-default-apps --user-data-dir=""$profiles"" --remote-debugging-port=9228 about:blank"
$link.WorkingDirectory=Split-Path $edge
$link.Save()
Set-Content -LiteralPath (Join-Path $cfg 'dock.txt') -Encoding utf8 -Value ($edge.ToLowerInvariant(),$shortcut,'Microsoft Edge',$edge -join [char]9)
$html=Join-Path $qa 'fullscreen.html'
@'
<!doctype html><title>WacOS fullscreen test</title><style>html{background:#24795b;color:#fff}button{margin:60px;padding:30px}</style>
<button onclick="document.documentElement.requestFullscreen()">Fullscreen</button>
'@ | Set-Content -LiteralPath $html -Encoding utf8
$fileUri=[Uri]::new($html).AbsoluteUri
function AppWindows([string]$app) {
    $ids=@(Get-Process $app -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Id)
    [WacWin]::All() | Where-Object {$_.Visible -and $_.Class -eq 'Chrome_WidgetWin_1' -and $ids -contains $_.Pid}
}
function HasMonitorClient($w) {
    $m=[WacWin]::Screen($w.Hwnd).Screen
    $w.Client.Left -le $m.Left -and $w.Client.Top -le $m.Top -and $w.Client.Right -ge $m.Right -and $w.Client.Bottom -ge $m.Bottom
}
function Show-SelectorFrom($source,$expected,[string]$tag) {
    if (![WacWin]::Focus($source.Hwnd)) {
        Report-Window "$tag foreground-unavailable" ([WacWin]::Read([WacWin]::GetForegroundWindow()))
        return
    }
    try {
        [WacWin]::Key(18,$true); Start-Sleep -Milliseconds 140; [WacWin]::Tap(9)
        Start-Sleep -Milliseconds 550
        $selector=[WacWin]::All() | Where-Object {$_.Class -eq 'ShellSeletor' -and $_.Visible} | Select-Object -First 1
        Report-Window "$tag selector while Alt is held" $selector
    } finally {[WacWin]::Key(18,$false)}
    Start-Sleep -Milliseconds 800
    $end=[WacWin]::Read([WacWin]::GetForegroundWindow())
    Report-Window "$tag foreground after release" $end
    Write-Host "$tag source=$($source.Hwnd) expected=$($expected.Hwnd) changed=$($end.Hwnd -ne $source.Hwnd)"
}
function Eval-CDP($tab,[string]$expression) {
    $ws=[Net.WebSockets.ClientWebSocket]::new()
    $timer=[Threading.CancellationTokenSource]::new(12000)
    try {
      $ws.ConnectAsync([Uri]$tab.webSocketDebuggerUrl,$timer.Token).GetAwaiter().GetResult() | Out-Null
      $body=@{id=1;method='Runtime.evaluate';params=@{expression=$expression;returnByValue=$true;userGesture=$true;awaitPromise=$true}}|ConvertTo-Json -Compress -Depth 7
      $message=[ArraySegment[byte]]::new([Text.Encoding]::UTF8.GetBytes($body))
      $ws.SendAsync($message,[Net.WebSockets.WebSocketMessageType]::Text,$true,$timer.Token).GetAwaiter().GetResult() | Out-Null
      $buffer=[byte[]]::new(16384)
      do {
        $mem=[IO.MemoryStream]::new()
        do {$recv=$ws.ReceiveAsync([ArraySegment[byte]]::new($buffer),$timer.Token).GetAwaiter().GetResult();$mem.Write($buffer,0,$recv.Count)} until ($recv.EndOfMessage)
        $value=[Text.Encoding]::UTF8.GetString($mem.ToArray())|ConvertFrom-Json
      } until ($value.id -eq 1)
      if ($value.result.exceptionDetails) {throw ($value | ConvertTo-Json -Depth 6 -Compress)}
      return $value.result.result.value
    } finally {$ws.Dispose();$timer.Dispose()}
}
try {
    $s=Start-Shell
    $bp=Start-Process -FilePath $brave -ArgumentList "--no-first-run --disable-default-apps --user-data-dir=""$(Join-Path $qa 'brave-profile')"" --new-window ""$fileUri""" -PassThru
    $candidate=Wait-Window {$_.Visible -and $_.Class -eq 'Chrome_WidgetWin_1' -and $_.Title -match 'WacOS fullscreen test'} 30
    Report-Window 'Brave tab' $candidate
    $ep=Start-Process -FilePath $shortcut -PassThru
    $edgeWin=Wait-Window {$_.Visible -and $_.Class -eq 'Chrome_WidgetWin_1' -and $_.Title -match 'Edge'} 30
    if (!$edgeWin) { $edgeWin=AppWindows 'msedge' | Select-Object -First 1 }
    Report-Window 'Edge tab' $edgeWin
    if ($edgeWin -and $candidate) {
        Show-SelectorFrom $edgeWin $candidate 'Edge control Alt+Tab'
        Show-SelectorFrom $candidate $edgeWin 'Brave Alt+Tab'
    }
    if ($candidate -and [WacWin]::Focus($candidate.Hwnd)) {
        [WacWin]::Tap(122)
        Start-Sleep -Seconds 2
        $full=[WacWin]::Read($candidate.Hwnd)
        Report-Window 'Brave F11' $full
        Write-Host "Brave F11 monitor coverage $(HasMonitorClient $full)"
        try { Clip-Screenshot 'brave-f11' ([WacWin]::Screen($full.Hwnd).Screen) | Write-Host } catch {Write-Host "Screenshot unavailable: $_"}
        [WacWin]::Tap(122)
    }
    try {
        $pages=Invoke-RestMethod -Uri 'http://127.0.0.1:9228/json/list' -TimeoutSec 6
        $page=$pages | Where-Object {$_.type -eq 'page'} | Select-Object -First 1
        if (!$page -or !$edgeWin) {throw 'Edge DevTools or window unavailable'}
        [void](Eval-CDP $page "location.assign('$fileUri'); true")
        Start-Sleep -Seconds 2
        $pages=Invoke-RestMethod -Uri 'http://127.0.0.1:9228/json/list' -TimeoutSec 6
        $page=$pages | Where-Object {$_.type -eq 'page' -and $_.url -like '*fullscreen.html'} | Select-Object -First 1
        if (!$page) {throw 'Edge fixture page not active'}
        if ([WacWin]::Focus($edgeWin.Hwnd)) {
            $ok=Eval-CDP $page '(async()=>{await document.documentElement.requestFullscreen();return !!document.fullscreenElement})()'
            Start-Sleep -Seconds 2
            $full=[WacWin]::Read($edgeWin.Hwnd)
            Report-Window "Edge DOM fullscreen element=$ok monitorCoverage=$(HasMonitorClient $full)" $full
            try {Clip-Screenshot 'edge-html-fullscreen' ([WacWin]::Screen($full.Hwnd).Screen) | Write-Host } catch {Write-Host "Screenshot unavailable: $_"}
            [void](Eval-CDP $page 'document.exitFullscreen().then(()=>true)')
            [void](Eval-CDP $page "location.assign('https://www.youtube.com/watch?v=M7lc1UVf-VE'); true")
            Start-Sleep -Seconds 6
            $yt=Invoke-RestMethod -Uri 'http://127.0.0.1:9228/json/list' -TimeoutSec 6 | Where-Object {$_.type -eq 'page' -and $_.url -match 'youtube.com/watch'} | Select-Object -First 1
            if ($yt) {
                $state=Eval-CDP $yt '(async()=>{const b=document.querySelector(".ytp-fullscreen-button");const v=document.querySelector("video");if(!b||!v)return {title:document.title,hasVideo:!!v,hasButton:!!b};b.click();await new Promise(r=>setTimeout(r,900));return {title:document.title,fullscreen:!!document.fullscreenElement,videoState:v.readyState,error:v.error?.code}})()'
                Write-Host "YouTube state $($state|ConvertTo-Json -Compress)"
                $full=[WacWin]::Read($edgeWin.Hwnd)
                Report-Window "YouTube monitor coverage $(HasMonitorClient $full)" $full
                if ($state.fullscreen) {try {Clip-Screenshot 'youtube-fullscreen' ([WacWin]::Screen($full.Hwnd).Screen) | Write-Host } catch {}}
                [WacWin]::Tap(27)
            } else {Write-Host 'YouTube watch page unavailable'}
        }
    } catch {Write-Host "Edge fullscreen unverified: $_"}
    if ($candidate -and $edgeWin -and [WacWin]::Focus($candidate.Hwnd)) {
        $dock=Wait-Window {$_.Class -eq 'ShellDock' -and $_.Visible}
        if ($dock) {
            [WacWin]::MoveMouse(5,80)
            Start-Sleep -Seconds 2
            $screen=[WacWin]::Screen($dock.Hwnd).Screen
            $r=$dock.Rect
            $r.Top=[Math]::Max($screen.Top,$r.Top-80)
            $r.Bottom=[Math]::Min($screen.Bottom,$r.Bottom)
            $r.Left=[Math]::Max($screen.Left,$r.Left)
            $r.Right=[Math]::Min($screen.Right,$r.Right)
            try {
                Clip-Screenshot 'edge-bounce-before' $r | Write-Host
                [WacWin]::Flash($edgeWin.Hwnd,$true)
                for ($i=0;$i -lt 16;$i++) {
                    Clip-Screenshot ("edge-bounce-flash-{0:00}" -f $i) $r | Out-Null
                    Start-Sleep -Milliseconds 55
                }
                $fg=[WacWin]::Focus($edgeWin.Hwnd)
                for ($i=0;$i -lt 16;$i++) {
                    Clip-Screenshot ("edge-bounce-focus-{0:00}" -f $i) $r | Out-Null
                    Start-Sleep -Milliseconds 55
                }
                Write-Host "Edge receives a real FlashWindowEx request; focus restored=$fg; Dock capture $r"
            } catch {Write-Host "Dock visual evidence unavailable: $_"}
            [WacWin]::Flash($edgeWin.Hwnd,$false)
        }
    }
} finally {
    Stop-Shell
    foreach ($f in @((Join-Path $env:WA_QA_BIN 'shell.txt'),(Join-Path $env:APPDATA 'Shell\shell.txt'))) {
        if (Test-Path -LiteralPath $f) { Get-Content -LiteralPath $f -Tail 90 }
    }
}
