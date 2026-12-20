. "$PSScriptRoot\desktop.ps1"
$ErrorActionPreference='Stop'
$qa=$env:WA_QA_HOME
$csc="$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe"
$file=Join-Path $qa 'Fixture.cs'
@'
using System;
using System.Drawing;
using System.IO;
using System.Windows.Forms;
static class App {
    [STAThread] static void Main(string[] args) {
        Application.EnableVisualStyles();
        var form=new Form { Text="Stage Manager QA " + Path.GetFileNameWithoutExtension(Application.ExecutablePath),
             StartPosition=FormStartPosition.Manual, Bounds=new Rectangle(Int32.Parse(args[0]),Int32.Parse(args[1]),340,260) };
        form.Controls.Add(new Button { Text="Visible foreground target", Left=50,Top=80,Width=200 });
        Application.Run(form);
    }
}
'@ | Set-Content -LiteralPath $file -Encoding utf8
$exe=Join-Path $qa 'StageAlpha.exe'
& $csc /nologo /target:winexe "/out:$exe" /reference:System.Windows.Forms.dll /reference:System.Drawing.dll $file
if ($LASTEXITCODE) {throw 'Stage fixtures did not compile'}
$apps=@(foreach ($n in @('StageAlpha','StageBeta','StageGamma')) {
    $app=Join-Path $qa "$n.exe"
    if ($app -ne $exe) {Copy-Item -LiteralPath $exe -Destination $app}
    $app
})
$size=[WacWin]::Screen([IntPtr]::Zero).Screen
$scale=[WacWin]::GetDpiForWindow([WacWin]::GetForegroundWindow())
Write-Host "Stage runner monitor $size; foreground DPI $scale"
$fixtures=@(for ($i=0;$i -lt 3;$i++) {Start-Process -FilePath $apps[$i] -ArgumentList ($size.Left+180+$i*105),($size.Top+85+$i*80) -PassThru})
function StageWindows([string]$Label) {
    $r=@()
    foreach ($p in $fixtures) {
        $w=[WacWin]::All() | Where-Object {$_.Pid -eq $p.Id -and $_.Title -like 'Stage Manager QA*'} | Select-Object -First 1
        Report-Window $Label $w
        if ($w) {$r+=$w}
    }
    return $r
}
function Onscreen($items) {
    @($items | Where-Object {$_.Visible -and $_.Rect.Left -lt $size.Right -and $_.Rect.Right -gt $size.Left -and $_.Rect.Top -lt $size.Bottom -and $_.Rect.Bottom -gt $size.Top}).Count
}
try {
    Start-Sleep -Seconds 3
    $base=@(StageWindows 'before Shell')
    if ($base.Count -ne 3) {throw 'The three applications did not open'}
    [void][WacWin]::Focus($base[2].Hwnd)
    Set-ShellSettings @('organizador=1','palco_janelas=todas','palco_visual=macos','palco_recentes=1','clique_mostra_mesa=palco','janelas_mac=0','liquid_glass=1')
    $s=Start-Shell
    $strip=Wait-Window {$_.Class -eq 'ShellOrganizador' -and $_.Visible}
    Report-Window 'Stage strip' $strip
    if (!$strip) {throw 'Stage Manager did not show its strip'}
    $active=[WacWin]::Focus($base[2].Hwnd)
    Start-Sleep -Seconds 2
    $stage=@(StageWindows 'active stage')
    try {Clip-Screenshot 'stage-active' $size | Write-Host} catch {Write-Host "Screenshot unavailable: $_"}
    Write-Host "Stage before desktop click focus=$active onScreen=$(Onscreen $stage)"
    $desk=$null
    for ($yy=$size.Bottom-190;$yy -gt $size.Top+55 -and !$desk;$yy-=34) {
        for ($xx=$size.Right-235;$xx -gt $size.Left+240 -and !$desk;$xx-=41) {
            $hit=[WacWin]::At($xx,$yy)
            if ($hit.Class -match '^(SequoiaMesa|Progman|WorkerW|SysListView32)
    Start-Sleep -Seconds 2
    $deskt=@(StageWindows 'after desktop click')
    Write-Host "Stage after desktop click onScreen=$(Onscreen $deskt)"
    try {Clip-Screenshot 'stage-desktop' $size | Write-Host} catch {}
    [WacWin]::Click($x,$y)
    Start-Sleep -Seconds 2
    $back=@(StageWindows 'after second desktop click')
    Write-Host "Stage after second desktop click onScreen=$(Onscreen $back)"
    $strip=Wait-Window {$_.Class -eq 'ShellOrganizador' -and $_.Visible} 5
    if ($strip) {
        $rx=$strip.Rect
        $dpi=if ($strip.Dpi) {$strip.Dpi} else {96}
        $tx=$rx.Left+[int]($rx.Width/2)
        $spots=@()
        $last=0
        for ($dy=25;$dy -lt $rx.Height-25;$dy+=12) {
            $ty=$rx.Top+$dy
            $focusAt=[WacWin]::At($tx,$ty)
            if ($focusAt.Class -eq 'ShellOrganizador') {
                if (!$last) {$spots+=$ty+6}
                $last=1
            } else {$last=0}
        }
        Write-Host "Stage clickable tile rows $($spots -join ',')"
        $old=@($back | Where-Object {$_.Rect.Left -lt $size.Right} | Select-Object -ExpandProperty Hwnd)
        foreach ($ty in $spots) {
            [WacWin]::Click($tx,$ty)
            Start-Sleep -Seconds 2
            $selected=@(StageWindows "after clicking strip tile y=$ty")
            $restored=@($selected | Where-Object {$_.Rect.Left -lt $size.Right -and $old -notcontains $_.Hwnd})
            Write-Host "Stage tile y=$ty onScreen=$(Onscreen $selected) differentFixtureRestored=$($restored.Count)"
            if ($restored) {break}
        }
        try {Clip-Screenshot 'stage-tile' $size | Write-Host} catch {}
    }
    $parked=Join-Path $env:APPDATA 'Shell\palco-estacionadas.txt'
    if (Test-Path -LiteralPath $parked) { Write-Host 'Stage parking journal:'; Get-Content -LiteralPath $parked }
    Stop-Shell
    Start-Sleep -Seconds 1
    $ended=@(StageWindows 'after shutting down Shell')
    Write-Host "Stage after Shell shutdown onScreen=$(Onscreen $ended)"
} finally {
    Stop-Shell
    $fixtures | ForEach-Object { if (!$_.HasExited) {$_.Kill()} }
}
) {$desk=@($xx,$yy,$hit)}
        }
    }
    if (!$desk) {throw 'No empty desktop surface was reachable'}
    $x=$desk[0]
    $y=$desk[1]
    Report-Window "Stage verified desktop click at $x,$y" $desk[2]
    [WacWin]::Click($x,$y)
    Start-Sleep -Seconds 2
    $deskt=@(StageWindows 'after desktop click')
    Write-Host "Stage after desktop click onScreen=$(Onscreen $deskt)"
    try {Clip-Screenshot 'stage-desktop' $size | Write-Host} catch {}
    [WacWin]::Click($x,$y)
    Start-Sleep -Seconds 2
    $back=@(StageWindows 'after second desktop click')
    Write-Host "Stage after second desktop click onScreen=$(Onscreen $back)"
    $strip=Wait-Window {$_.Class -eq 'ShellOrganizador' -and $_.Visible} 5
    if ($strip) {
        $rx=$strip.Rect
        $dpi=if ($strip.Dpi) {$strip.Dpi} else {96}
        $tx=$rx.Left+[int]($rx.Width/2)
        $ty=$rx.Top+[int](65*$dpi/96)
        [WacWin]::Click($tx,$ty)
        Start-Sleep -Seconds 2
        $selected=@(StageWindows 'after clicking first strip tile')
        Write-Host "Stage after first tile onScreen=$(Onscreen $selected)"
        try {Clip-Screenshot 'stage-tile' $size | Write-Host} catch {}
    }
    $parked=Join-Path $env:APPDATA 'Shell\palco-estacionadas.txt'
    if (Test-Path -LiteralPath $parked) { Write-Host 'Stage parking journal:'; Get-Content -LiteralPath $parked }
    Stop-Shell
    Start-Sleep -Seconds 1
    $ended=@(StageWindows 'after shutting down Shell')
    Write-Host "Stage after Shell shutdown onScreen=$(Onscreen $ended)"
} finally {
    Stop-Shell
    $fixtures | ForEach-Object { if (!$_.HasExited) {$_.Kill()} }
}
