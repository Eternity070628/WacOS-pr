. "$PSScriptRoot\desktop.ps1"
$ErrorActionPreference='Stop'
$qa=$env:WA_QA_HOME
$edge=@("$env:ProgramFiles\Microsoft\Edge\Application\msedge.exe", "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe") | Where-Object {Test-Path -LiteralPath $_} | Select-Object -First 1
if (!$edge) {throw 'Missing Edge'}
Set-ShellSettings @('janelas_mac=1','barra_mac_propria=1','dock_pulo_mac=1','pulo_notificacao=1','animar_abertura=1','ampliacao=0','liquid_glass=1')
$profiles=Join-Path $qa 'edge-profile'
$shortcut=Join-Path $qa 'Microsoft Edge.lnk'
$link=(New-Object -ComObject WScript.Shell).CreateShortcut($shortcut)
$link.TargetPath=$edge
$link.Arguments="--no-first-run --disable-default-apps --user-data-dir=""$profiles"" --remote-debugging-port=9228 http://127.0.0.1:8775/fullscreen.html"
$link.WorkingDirectory=Split-Path $edge
$link.Save()
$cfg=Join-Path $env:APPDATA 'Shell'
Set-Content -LiteralPath (Join-Path $cfg 'dock.txt') -Encoding utf8 -Value (($edge.ToLowerInvariant(),$shortcut,'Microsoft Edge',$edge) -join [char]9)
$html=Join-Path $qa 'fullscreen.html'
@'
<!doctype html><title>Edge localhost fullscreen fixture</title>
<style>html{background:#24795b;color:#fff}button{margin:60px;padding:30px}</style>
<button onclick="document.documentElement.requestFullscreen()">Fullscreen</button>
'@ | Set-Content -LiteralPath $html -Encoding utf8
$listener=Start-Process -FilePath 'python' -ArgumentList "-m http.server 8775 --bind 127.0.0.1 --directory ""$qa""" -WindowStyle Hidden -PassThru

function AppWindows([string]$app) {
    $ids=@(Get-Process $app -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Id)
    [WacWin]::All() | Where-Object {$_.Visible -and $_.Class -eq 'Chrome_WidgetWin_1' -and $ids -contains $_.Pid}
}
function HasMonitorClient($w) {
    $m=[WacWin]::Screen($w.Hwnd).Screen
    $w.Client.Left -le $m.Left -and $w.Client.Top -le $m.Top -and $w.Client.Right -ge $m.Right -and $w.Client.Bottom -ge $m.Bottom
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

function Evidence([string]$name,$r) {
    try {Clip-Screenshot $name $r | Out-Null} catch {Write-Host "capture $name unavailable: $_"}
}
function DockBounds($dock) {
    $screen=[WacWin]::Screen($dock.Hwnd).Screen
    $r=$dock.Rect
    $r.Top=[Math]::Max($screen.Top,$r.Top-100)
    $r.Bottom=[Math]::Min($screen.Bottom,$r.Bottom)
    $r.Left=[Math]::Max($screen.Left,$r.Left)
    $r.Right=[Math]::Min($screen.Right,$r.Right)
    return $r
}
try {
    $s=Start-Shell
    $f=Wait-Window {$_.Visible -and $_.Class -eq 'ShellDockFundo'}
    Report-Window 'Before launch Dock glass' $f
    $e=$null
    $fromDock=$false
    if ($f) {
        $r=DockBounds $f
        Evidence 'edge-closed-dock' $r
        $x=$f.Rect.Left+146
        $y=$f.Rect.Top+[int]($f.Rect.Height*0.45)
        Report-Window "Dock icon click target $x,$y" ([WacWin]::At($x,$y))
        [WacWin]::Click($x,$y)
        [WacWin]::MoveMouse($r.Left+3,$r.Top-15)
        for ($i=0;$i -lt 22;$i++) {
            Evidence ("edge-launch-{0:00}" -f $i) $r
            Start-Sleep -Milliseconds 65
        }
        $e=AppWindows 'msedge' | Select-Object -First 1
        $fromDock=[bool]$e
    }
    if (!$e) { Start-Process -FilePath $shortcut; $e=Wait-Window {$_.Visible -and $_.Class -eq 'Chrome_WidgetWin_1' -and $_.Title -match 'Edge'} 20 }
    Report-Window "Edge from Dock=$fromDock" $e
    if (!$e) {throw 'No Edge browser window'}
    $pages=Invoke-RestMethod -Uri 'http://127.0.0.1:9228/json/list' -TimeoutSec 8
    $page=$pages | Where-Object {$_.type -eq 'page'} | Select-Object -First 1
    if (!$page) {throw 'No debug page in isolated Edge profile'}
    if (!$page.url.StartsWith('http://127.0.0.1:8775')) {
        [void](Eval-CDP $page "location.assign('http://127.0.0.1:8775/fullscreen.html'); true")
        Start-Sleep -Seconds 2
        $pages=Invoke-RestMethod -Uri 'http://127.0.0.1:9228/json/list' -TimeoutSec 8
        $page=$pages | Where-Object {$_.url -match 'fullscreen.html'} | Select-Object -First 1
    }
    if ($page -and [WacWin]::Focus($e.Hwnd)) {
        $ok=Eval-CDP $page '(async()=>{await document.documentElement.requestFullscreen();return !!document.fullscreenElement})()'
        Start-Sleep -Seconds 2
        $full=[WacWin]::Read($e.Hwnd)
        Report-Window "Edge HTML fullscreen entered=$ok monitorCoverage=$(HasMonitorClient $full)" $full
        Evidence 'edge-html-fullscreen' ([WacWin]::Screen($full.Hwnd).Screen)
        [void](Eval-CDP $page 'document.exitFullscreen().then(()=>true)')
        [void](Eval-CDP $page "location.assign('https://www.youtube.com/watch?v=M7lc1UVf-VE'); true")
        Start-Sleep -Seconds 8
        $yt=@(Invoke-RestMethod -Uri 'http://127.0.0.1:9228/json/list' -TimeoutSec 6) | ForEach-Object {$_} | Where-Object {$_.type -eq 'page' -and $_.url -match 'youtube.com/watch'} | Select-Object -First 1
        if ($yt) {
            $state=Eval-CDP $yt '(async()=>{const b=document.querySelector(".ytp-fullscreen-button");const v=document.querySelector("video");if(!b||!v)return {title:document.title,hasVideo:!!v,hasButton:!!b};b.click();await new Promise(r=>setTimeout(r,900));return {title:document.title,fullscreen:!!document.fullscreenElement,videoState:v.readyState,error:v.error?.code,consent:!!document.querySelector("ytd-consent-bump-v2-lightbox")}})()'
            $full=[WacWin]::Read($e.Hwnd)
            Write-Host "YouTube state $($state|ConvertTo-Json -Compress)"
            Report-Window "YouTube monitor coverage $(HasMonitorClient $full)" $full
            if ($state.fullscreen) {Evidence 'edge-youtube-fullscreen' ([WacWin]::Screen($full.Hwnd).Screen)}
            [WacWin]::Tap(27)
        } else {Write-Host "YouTube watch page unavailable: $($page.url)"}
    } else {Write-Host 'Edge fixture focus or local HTTP page unavailable'}
} finally {
    if (!$listener.HasExited) {$listener.Kill()}
    Stop-Shell
    $log=Join-Path $env:WA_QA_BIN 'shell.log'
    if (Test-Path -LiteralPath $log) { Get-Content -LiteralPath $log -Tail 95 }
}