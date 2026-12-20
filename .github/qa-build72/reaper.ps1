. "$PSScriptRoot\desktop.ps1"
$ErrorActionPreference='Stop'
$qa=$env:WA_QA_HOME
$setup=Join-Path $qa 'reaper786.exe'
curl.exe -fLsS --retry 2 --max-time 100 -o $setup 'https://www.reaper.fm/files/7.x/reaper786_x64-install.exe'
if ($LASTEXITCODE) {throw 'REAPER official installer download failed'}
$sig=Get-AuthenticodeSignature -LiteralPath $setup
Write-Host "REAPER signer=$($sig.SignerCertificate.Subject), status=$($sig.Status)"
if ($sig.Status -ne 'Valid' -or $sig.SignerCertificate.Subject -notmatch 'Cockos') {throw 'REAPER is not signed by Cockos'}
$reaperDir=Join-Path $qa 'reaper'
& "$env:ProgramFiles\7-Zip\7z.exe" x -y "-o$reaperDir" $setup | Select-Object -Last 7 | Write-Host
$reaper=(Get-ChildItem -LiteralPath $reaperDir -Recurse -Filter reaper.exe | Select-Object -First 1).FullName
if (!$reaper) {throw 'REAPER executable not found in signed package'}
$ff=Get-Command ffmpeg -ErrorAction SilentlyContinue
if (!$ff) {
    python -m pip --disable-pip-version-check install --user imageio-ffmpeg==0.6.0
    if ($LASTEXITCODE) {throw 'FFmpeg unavailable'}
    $ffPath=python -c 'import imageio_ffmpeg; print(imageio_ffmpeg.get_ffmpeg_exe())'
} else { $ffPath=$ff.Source }
$media=Join-Path $qa 'wacos-test-pattern.mp4'
& $ffPath -hide_banner -loglevel error -f lavfi -i 'testsrc2=size=640x360:rate=24' -f lavfi -i 'anullsrc=r=48000:cl=stereo' -t 7 -c:v libx264 -pix_fmt yuv420p -c:a aac $media
if ($LASTEXITCODE) {throw 'Could not generate the video fixture'}
function ReaperVideo($proc) {
    [WacWin]::All() | Where-Object {$_.Visible -and $_.Pid -eq $proc.Id -and ($_.Title -match '^Video( Window)?$' -or $_.Class -match 'REAPER.*[Vv]ideo')} | Select-Object -First 1
}
function DumpReaper($proc) {
    [WacWin]::All() | Where-Object {$_.Pid -eq $proc.Id -and $_.Visible} | ForEach-Object { Report-Window 'REAPER visible' $_ }
}
function VideoCoversMonitor($w) {
    if (!$w) {return $false}
    $screen=[WacWin]::Screen($w.Hwnd).Screen
    $w.Rect.Left -le $screen.Left+2 -and $w.Rect.Top -le $screen.Top+2 -and $w.Rect.Right -ge $screen.Right-2 -and $w.Rect.Bottom -ge $screen.Bottom-2
}
function Shadows([string]$phase,[IntPtr]$video,[int]$pidApp) {
    $list=@([WacWin]::All() | Where-Object {$_.Visible -and $_.Class -match 'Sombra' -and ($_.Owner -eq $video -or $_.Pid -eq $pidApp)})
    foreach ($w in $list) {Report-Window "$phase shadow" $w}
    Write-Host "$phase relevant visible shadows=$($list.Count)"
}
function Run-video([string]$mode) {
    $config=Join-Path $qa "$mode-reaper.ini"
    $lua=Join-Path $qa "$mode-open-video.lua"
    $marker=Join-Path $qa "$mode-lua.log"
    @'
local f = io.open([[@MARKER@]],"w")
if not f then return end
f:write("REAPER action script running\n")
local file= [[@VIDEO@]]
if reaper.CountMediaItems(0)==0 then
  reaper.InsertMedia(file,0)
end
f:write("Media items "..reaper.CountMediaItems(0).."\n")
local id=0
for _,b in ipairs({40000,50000}) do
  for i=b,b+1250 do
    local v=reaper.kbd_getTextFromCmd(i,0) or ""
    if v:lower():find("video window",1,true) and (v:lower():find("show",1,true) or v:lower():find("toggle",1,true)) then
      f:write("Selected "..i.." "..v.."\n")
      id=i
      break
    end
  end
  if id~=0 then break end
end
reaper.SetEditCurPos(1.0,true,false)
if id~=0 then reaper.Main_OnCommand(id,0) end
f:close()
'@.Replace('@MARKER@',$marker).Replace('@VIDEO@',$media) | Set-Content -LiteralPath $lua -Encoding utf8
    Set-Content -LiteralPath $config -Value @('[REAPER]','newprojdo=0','audiomode=4','audio_driver=0')
    $p=Start-Process -FilePath $reaper -WorkingDirectory (Split-Path $reaper) -ArgumentList "-newinst -nosplash -cfgfile ""$config"" ""$media"" ""$lua""" -PassThru
    try {
        $main=Wait-Window {$_.Pid -eq $p.Id -and $_.Visible -and $_.Class -eq 'REAPERwnd'} 20
        Report-Window "$mode main" $main
        if (!$main) {DumpReaper $p; throw 'REAPER main window did not open'}
        for ($attempt=0;$attempt -lt 19;$attempt++) {
            $dialogs=@([WacWin]::All() | Where-Object {$_.Pid -eq $p.Id -and $_.Visible -and $_.Class -eq '#32770' -and $_.Hwnd -ne $main.Hwnd})
            foreach ($a in $dialogs) {
                Report-Window "$mode startup dialog" $a
                $children=[WacWin]::Children($a.Hwnd) | Where-Object {$_.Title}
                Write-Host "$mode startup contents: $($children.Title -join ' | ')"
                $answer=$children | Where-Object {$_.Class -eq 'Button' -and ($_.Title -replace '&','') -match '^(No|Cancel|Still Evaluating|OK|Close)([.! ]*)$'
} | Sort-Object -Property @{Expression={if ($_.Title -match 'No|Cancel|evaluating'){0}else{1}}} | Select-Object -First 1
                if ($children.Title -match 'You have not yet selected an audio device') {
                    $answer=$children | Where-Object {($_.Title -replace '&','') -eq 'Yes'} | Select-Object -First 1
                }
                if ($a.Title -match '^REAPER Preferences') {
                    foreach ($combo in [WacWin]::Children($a.Hwnd) | Where-Object {$_.Class -eq 'ComboBox'}) {
                        if ([WacWin]::SelectCombo($combo.Hwnd,'Dummy Audio')) {
                            Write-Host "$mode selected Dummy Audio"
                            Start-Sleep -Milliseconds 300
                            $answer=[WacWin]::Children($a.Hwnd) | Where-Object {$_.Class -eq 'Button' -and $_.Title -eq 'OK'} | Select-Object -First 1
                            break
                        }
                    }
                }
                if ($a.Title -match '^About REAPER') {
                    $answer=$children | Where-Object {$_.Class -eq 'Button' -and $_.Title -match '^Still evaluating'} | Select-Object -First 1
                }
                if ($a.Title -match '^Building Peaks') {$answer=$null}
                if ($answer) { [WacWin]::Button($answer.Hwnd) }
            }
            if (!$dialogs -and (Test-Path -LiteralPath $marker)) {break}
            Start-Sleep -Milliseconds 900
        }
        if (Test-Path -LiteralPath $marker) {Get-Content -LiteralPath $marker | Write-Host}
        if (![WacWin]::Focus($main.Hwnd)) {Report-Window "$mode focus was not obtained" ([WacWin]::Read([WacWin]::GetForegroundWindow())); return}
        if (!(ReaperVideo $p)) {
            [WacWin]::Key(17,$true); [WacWin]::Key(16,$true)
            try {[WacWin]::Tap(86)} finally {[WacWin]::Key(16,$false); [WacWin]::Key(17,$false)}
        }
        Start-Sleep -Seconds 2
        $vid=ReaperVideo $p
        Report-Window "$mode native video window" $vid
        if (!$vid) {DumpReaper $p; throw 'REAPER did not open its video preview'}
        $screen=[WacWin]::Screen($vid.Hwnd).Screen
        Write-Host "$mode windowed clip region $([WacWin]::Region($vid.Hwnd)); editor styled=$([WacWin]::CustomFrame($main.Hwnd)); preview styled=$([WacWin]::CustomFrame($vid.Hwnd))"
        if (![WacWin]::CustomFrame($main.Hwnd)) {throw 'The main REAPER editor no longer gets its WacOS frame'}
        if ([WacWin]::CustomFrame($vid.Hwnd) -or ![WacWin]::Region($vid.Hwnd).StartsWith('0/')) {throw 'The preview still has a WacOS window region'}
        try {Clip-Screenshot "$mode-reaper-window" $screen | Write-Host} catch {}
        $x=$vid.Client.Left+[int]($vid.Client.Width/2)
        $y=$vid.Client.Top+[int]($vid.Client.Height/2)
        # A still frame avoids a playback/device error obscuring the fullscreen comparison.
        [WacWin]::RightClick($x,$y)
        Start-Sleep -Milliseconds 500
        $menu=[WacWin]::All() | Where-Object {$_.Visible -and $_.Class -eq '#32768' -and $_.Pid -eq $p.Id} | Select-Object -First 1
        $usedMenu=$false
        if ($menu) {
            $items=[WacWin]::MenuItems($menu.Hwnd)
            Write-Host "$mode video options: $($items -join ' | ')"
            for ($i=0;$i -lt $items.Length;$i++) {
                if ($items[$i] -replace '&','' -match '^Full\s*screen') {
                    $my=($menu.Rect.Top+4+[int](($i+0.5) * (($menu.Rect.Height-8)/$items.Length)))
                    [WacWin]::Click(($menu.Rect.Left+75),$my)
                    $usedMenu=$true
                    break
                }
            }
        }
        if (!$usedMenu) {
            [WacWin]::Tap(27)
            [WacWin]::Click($x,$y); [WacWin]::Click($x,$y)
        }
        Start-Sleep -Seconds 2
        $full=ReaperVideo $p
        if (!(VideoCoversMonitor $full)) {
            [WacWin]::Click($x,$y); [WacWin]::Click($x,$y)
            Start-Sleep -Seconds 1
            $full=ReaperVideo $p
        }
        $isFull=VideoCoversMonitor $full
        Report-Window "$mode REAPER fullscreen=$isFull" $full
        if (!$isFull) { DumpReaper $p; throw 'REAPER did not enter fullscreen' }
        Write-Host "$mode fullscreen clip region $([WacWin]::Region($full.Hwnd))"
        if (![WacWin]::Region($full.Hwnd).StartsWith('0/')) {throw 'Fullscreen video is still clipped'}
        if ([WacWin]::All() | Where-Object {$_.Owner -eq $full.Hwnd -and $_.Visible -and $_.Class -match '^MacJanela'}) {throw 'The native preview still has a WacOS frame overlay'}
        [WacWin]::All() | Where-Object {$_.Owner -eq $full.Hwnd -and $_.Visible} | ForEach-Object {Report-Window "$mode visible fullscreen child" $_}
        try {Clip-Screenshot "$mode-reaper-fullscreen" $screen | Write-Host} catch {}
        Shadows "$mode before close" $full.Hwnd $p.Id
        [WacWin]::Close($full.Hwnd)
        Start-Sleep -Milliseconds 500
        Shadows "$mode at 0.5 sec after close" $full.Hwnd $p.Id
        $still=ReaperVideo $p
        if ($still) {
            Report-Window "$mode first close exits fullscreen" $still
            [WacWin]::Close($still.Hwnd)
        }
        Start-Sleep -Seconds 3
        Report-Window "$mode video visible after close" (ReaperVideo $p)
        Shadows "$mode at 3.5 sec after close" $full.Hwnd $p.Id
        if (ReaperVideo $p) {throw 'The native preview is still visible after closing'}
        Write-Host 'Verified native fullscreen coverage and preview close while the main editor retains WacOS chrome'
        try {Clip-Screenshot "$mode-reaper-after-close" $screen | Write-Host} catch {}
    } finally {
        if (!$p.HasExited) {
            $app=Wait-Window {$_.Visible -and $_.Pid -eq $p.Id -and $_.Class -eq 'REAPERwnd'} 2
            if ($app) { [WacWin]::Close($app.Hwnd) }
            Start-Sleep -Milliseconds 750
            if (!$p.HasExited) {$p.Kill()}
        }
    }
}
try {
    Set-ShellSettings @('janelas_mac=1','barra_mac_propria=1','liquid_glass=1','vidro_real=1')
    $s=Start-Shell
    Run-video 'patched-build72'
} finally {Stop-Shell}
