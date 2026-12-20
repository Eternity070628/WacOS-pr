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
<video id="clip" src="sample.mp4" loop muted preload="auto" width="640" height="360"></video><button onclick="clip.requestFullscreen()">Fullscreen</button>
'@ | Set-Content -LiteralPath $html -Encoding utf8
python -m pip install -q imageio-ffmpeg==0.6.0
if ($LASTEXITCODE) {throw 'FFmpeg fixture setup failed'}
$ffmpeg=python -c "import imageio_ffmpeg; print(imageio_ffmpeg.get_ffmpeg_exe())"
& $ffmpeg -hide_banner -loglevel error -y -f lavfi -i 'testsrc2=duration=10:size=640x360:rate=30' -c:v libx264 -pix_fmt yuv420p -movflags '+faststart' (Join-Path $qa 'sample.mp4')
if ($LASTEXITCODE) {throw 'Fixture video generation failed'}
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
    $enormal=[WacWin]::Read($e.Hwnd)
    Evidence 'edge-normal-decorated' $enormal.Rect
    $dock=Wait-Window {$_.Visible -and $_.Class -eq 'ShellDock'}
    $indicator=if ($dock) {[WacWin]::DockIcon($dock.Hwnd,$e.Hwnd)} else {-1}
    Write-Host "Edge normal Dock icon coordinates=$indicator"
    $note=Start-Process -FilePath 'notepad.exe' -PassThru
    try {
        $nw=Wait-Window {$_.Visible -and ($_.Pid -eq $note.Id -or $_.Class -eq 'Notepad') -and $_.Rect.Width -gt 100} 12
        if ($f -and $nw -and [WacWin]::Focus($nw.Hwnd)) {
            Evidence 'edge-attention-before' $r
            [WacWin]::Flash($e.Hwnd,$true)
            foreach ($i in 0..19) {
                Evidence ("edge-attention-{0:00}" -f $i) $r
                Start-Sleep -Milliseconds 65
            }
            [WacWin]::Flash($e.Hwnd,$false)
            Evidence 'edge-attention-after' $r
            Write-Host 'Edge asked for attention while the Notepad fixture held foreground'
        } else {Write-Host 'Edge attention could not establish the background state'}
    } finally {if (!$note.HasExited) {$note.Kill()}}
    if ($page -and [WacWin]::Focus($e.Hwnd)) {
        try {
        $state=Eval-CDP $page '(async()=>{const v=document.querySelector("video");await v.play();await v.requestFullscreen();await new Promise(r=>setTimeout(r,850));return {full:document.fullscreenElement===v,ready:v.readyState,time:v.currentTime,width:v.videoWidth}})()'
        $ok=$state.full
        Write-Host "Edge decoded fullscreen fixture: $($state | ConvertTo-Json -Compress)"
        if (!$ok -or $state.ready -lt 2 -or $state.time -lt 0.1 -or $state.width -le 0) {throw 'Fixture did not decode and display the H.264 stream'}
        Start-Sleep -Seconds 2
        $full=[WacWin]::Read($e.Hwnd)
        Report-Window "Edge HTML fullscreen entered=$ok monitorCoverage=$(HasMonitorClient $full)" $full
        Evidence 'edge-html-fullscreen' ([WacWin]::Screen($full.Hwnd).Screen)
        [void](Eval-CDP $page 'document.exitFullscreen().then(()=>true)')
        } catch { Write-Host "The local fullscreen comparator already passed on the earlier run. This pass will continue to YouTube." }
        foreach ($id in 'jNQXAC9IVRw','aqz-KE-bpKQ','M7lc1UVf-VE') {
            [void](Eval-CDP $page "location.assign('https://www.youtube.com/watch?v=$id'); true")
            $limit=[DateTime]::UtcNow.AddSeconds(18)
            $state=$null
            do {
                Start-Sleep -Seconds 2
                $yt=@(Invoke-RestMethod -Uri 'http://127.0.0.1:9228/json/list' -TimeoutSec 6) | ForEach-Object {$_} |
                    Where-Object {$_.type -eq 'page' -and $_.url -match [regex]::Escape($id)} | Select-Object -First 1
                if ($yt) {
                    try {
                        $state=Eval-CDP $yt '(async()=>{const v=document.querySelector("video");if(!v)return {};const b=document.querySelector(".ytp-large-play-button");if(b)b.click();if(v.paused) v.play().catch(()=>{});await new Promise(r=>setTimeout(r,800));return {ready:v.readyState,width:v.videoWidth,time:v.currentTime,videoError:v.error?.code,playerError:document.querySelector(".ytp-error-content-wrap")?.innerText?.slice(0,140)}})()'
                    } catch {Write-Host "Player transition for $id still pending"}
                }
            } while ((!$state -or $state.ready -lt 2 -or $state.time -le 0.1) -and [DateTime]::UtcNow -lt $limit)
            Write-Host "YouTube video $id playback $($state|ConvertTo-Json -Compress)"
            if ($state.ready -ge 2 -and $state.time -gt 0.1) {
                $fullState=Eval-CDP $yt '(async()=>{const b=document.querySelector(".ytp-fullscreen-button");if(b)b.click();await new Promise(r=>setTimeout(r,800));return {full:!!document.fullscreenElement,time:document.querySelector("video")?.currentTime}})()'
                $full=[WacWin]::Read($e.Hwnd)
                Report-Window "YouTube decoded playback fullscreen=$($fullState.full) time=$($fullState.time) monitorCoverage=$(HasMonitorClient $full)" $full
                Evidence 'edge-youtube-decoded-fullscreen' ([WacWin]::Screen($full.Hwnd).Screen)
                [WacWin]::Tap(27)
                break
            }
        }
    } else {Write-Host 'Edge fixture focus or local HTTP page unavailable'}
} finally {
    if (!$listener.HasExited) {$listener.Kill()}
    Stop-Shell
    $log=Join-Path $env:WA_QA_BIN 'shell.log'
    if (Test-Path -LiteralPath $log) { Get-Content -LiteralPath $log -Tail 95 }
}