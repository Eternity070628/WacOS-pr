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
function CaptureLayered([string]$name,$r) {
    $file=Join-Path $env:WA_QA_HOME "$name.png"
    $image=[Drawing.Bitmap]::new($r.Width,$r.Height)
    $g=[Drawing.Graphics]::FromImage($image)
    $screen=[WacWin]::GetDC([IntPtr]::Zero)
    $dest=$g.GetHdc()
    try {
        if (![WacWin]::BitBlt($dest,0,0,$r.Width,$r.Height,$screen,$r.Left,$r.Top,0x40CC0020)) {throw 'CAPTUREBLT failed'}
    } finally {
        $g.ReleaseHdc($dest)
        [void][WacWin]::ReleaseDC([IntPtr]::Zero,$screen)
    }
    try {$image.Save($file,[Drawing.Imaging.ImageFormat]::Png)} finally {$g.Dispose();$image.Dispose()}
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
        $iconWindow=[WacWin]::At($x,$y).Hwnd
        [WacWin]::Click($x,$y)
        [WacWin]::MoveMouse($r.Left+3,$r.Top-15)
        for ($i=0;$i -lt 45;$i++) {
            [void][WacWin]::DwmFlush()
            if (($i % 2) -eq 0) {
                Evidence ("edge-launch-{0:00}" -f $i) $r
                CaptureLayered ("edge-layered-{0:00}" -f $i) $r
            } else {
                CaptureLayered ("edge-layered-{0:00}" -f $i) $r
                Evidence ("edge-launch-{0:00}" -f $i) $r
            }
            Write-Host "FRAME $i icon=$([WacWin]::PositionState($iconWindow)) hit=$(([WacWin]::At($x,$y)).Class) glass=$([WacWin]::PositionState($f.Hwnd))"
            Start-Sleep -Milliseconds 28
        }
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