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
    $ff=Get-Command ffmpeg -ErrorAction SilentlyContinue
    if (!$ff) {
        $ffPath=python -c 'import imageio_ffmpeg; print(imageio_ffmpeg.get_ffmpeg_exe())'
    } else {$ffPath=$ff.Source}
    if (!(Test-Path -LiteralPath $ffPath)) {throw 'FFmpeg is unavailable'}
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
        $iconWindow=[WacWin]::At($x,$y).Hwnd
        $captureWidth=$f.Rect.Width
        $captureHeight=[Math]::Min(60,$f.Rect.Height)
        $captureX=$f.Rect.Left
        $captureY=$f.Rect.Bottom-$captureHeight
        $raw=Join-Path $qa 'dock-desktop-duplication.bgra'
        $stderr=Join-Path $qa 'dock-desktop-duplication.log'
        $filter="ddagrab=output_idx=0:framerate=60:draw_mouse=0:video_size=$($captureWidth)x$($captureHeight):offset_x=$($captureX):offset_y=$($captureY),hwdownload,format=bgra"
        $grab=Start-Process -FilePath $ffPath -ArgumentList "-y -hide_banner -loglevel warning -filter_complex $filter -t 3.6 -f rawvideo -pix_fmt bgra ""$raw""" -RedirectStandardError $stderr -WindowStyle Hidden -PassThru
        Start-Sleep -Milliseconds 750
        [WacWin]::Click($x,$y)
        [WacWin]::MoveMouse($r.Left+3,$r.Top-15)
        for ($i=0;$i -lt 45;$i++) {
            Evidence ("edge-launch-{0:00}" -f $i) $r
            Write-Host "FRAME $i icon=$([WacWin]::PositionState($iconWindow)) hit=$(([WacWin]::At($x,$y)).Class) glass=$([WacWin]::PositionState($f.Hwnd))"
            Start-Sleep -Milliseconds 28
        }
        if (!$grab.WaitForExit(6500)) {$grab.Kill();$grab.WaitForExit()}
        Get-Content -LiteralPath $stderr -ErrorAction SilentlyContinue | Write-Host
        if (Test-Path -LiteralPath $raw) {
            @'
import sys,json,pathlib
source=pathlib.Path(sys.argv[1])
w,h=map(int,sys.argv[2:])
n=w*h*4
d=source.read_bytes()
print("DXGI source video frames "+str(len(d)//n))
metrics=[]
for o in range(0,len(d)-n+1,n):
    count=0
    for y in range(max(0,h-46),h-6,2):
        for x in range(10,w-10,2):
            o2=o+(y*w+x)*4
            b,g,r=d[o2:o2+3]
            count+=max(b,g,r)-min(b,g,r)>55 and max(b,g,r)>110
    metrics.append(count)
if metrics:
    initial=max(metrics[:30])
    print("DXGI true flat frames bounded by normal Dock colors "+json.dumps([i for i,c in enumerate(metrics) if c<0.08*initial and any(x>0.5*initial for x in metrics[:i]) and any(x>0.5*initial for x in metrics[i+1:])]))
    print("DXGI samples "+json.dumps(metrics))
'@ | python -B - $raw $captureWidth $captureHeight | Write-Host
        } else {Write-Host "DXGI desktop duplication did not provide frames, exit $($grab.ExitCode)"}
        $e=AppWindows 'msedge' | Select-Object -First 1
        $fromDock=[bool]$e
    }
    if (!$e) { Start-Process -FilePath $shortcut; $e=Wait-Window {$_.Visible -and $_.Class -eq 'Chrome_WidgetWin_1' -and $_.Title -match 'Edge'} 20 }
    Report-Window "Edge from Dock=$fromDock" $e
    if (!$e) {throw 'No Edge browser window'}
    $wnd=[WacWin]::All() | Where-Object {$_.Visible -and $_.Class -eq 'Chrome_WidgetWin_1' -and $_.Pid -eq $e.Pid} | Select-Object -First 1
    if ($wnd) { Report-Window 'Edge stably visible' $wnd }
    if (!$fromDock) {throw 'This sample did not launch via Dock'}
} finally {
    if (!$listener.HasExited) {$listener.Kill()}
    Stop-Shell
    $log=Join-Path $env:WA_QA_BIN 'shell.log'
    if (Test-Path -LiteralPath $log) { Get-Content -LiteralPath $log -Tail 95 }
}