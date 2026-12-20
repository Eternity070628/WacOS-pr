. "$PSScriptRoot\desktop.ps1"
$ErrorActionPreference='Stop'
$mode=$env:WA_QA_MODE
$qa=$env:WA_QA_HOME
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class QaDesktopColor {
    [DllImport("user32.dll",CharSet=CharSet.Unicode)]
    public static extern bool SystemParametersInfo(uint action,uint param,string s,uint flags);
}
'@
function ColorWallpaper([Drawing.Color]$color) {
    $p=Join-Path $qa 'solid-wallpaper.bmp'
    $b=[Drawing.Bitmap]::new(1024,768)
    $g=[Drawing.Graphics]::FromImage($b)
    try {$g.Clear($color);$b.Save($p,[Drawing.Imaging.ImageFormat]::Bmp)} finally {$g.Dispose();$b.Dispose()}
    Write-Host "Guest wallpaper set: $([QaDesktopColor]::SystemParametersInfo(20,0,$p,3))"
}
function Capture([string]$tag,$r) {
    try {
       $png=Clip-Screenshot $tag $r
       if ($png) {Write-Host "$tag captured $r"}
       return $png
    } catch {Write-Host "$tag capture unavailable: $_"}
}
function ColorProfile([string]$tag,$r) {
    $png=Capture $tag $r
    if (!$png) {return}
    $im=[Drawing.Bitmap]::new($png)
    $counts=@{}
    try {
        for ($yy=0;$yy -lt $im.Height;$yy+=4) {
            for ($xx=0;$xx -lt $im.Width;$xx+=4) {
                $p=$im.GetPixel($xx,$yy)
                $group="R$([int]($p.R/25)) G$([int]($p.G/25)) B$([int]($p.B/25))"
                $counts[$group]=1+[int]$counts[$group]
            }
        }
        Write-Host "$tag dominant pixel groups $(($counts.GetEnumerator() | Sort-Object Value -Descending | Select-Object -First 6 | ForEach-Object {"$($_.Name)=$($_.Value)"})-join ' | ')"
    } finally {$im.Dispose()}
}
function MenubarTrial([string]$name) {
    $bar=Wait-Window {$_.Class -eq 'ShellBarraDeMenus' -and $_.Visible}
    Report-Window "$name menu bar" $bar
    if (!$bar) {throw 'Menu bar did not open'}
    ColorProfile "$name-empty-bar" $bar.Rect
    $monitor=[WacWin]::Screen($bar.Hwnd).Screen
    foreach ($pos in 20,118,205) {
        $x=$bar.Rect.Left+$pos
        $y=$bar.Rect.Top+13
        [WacWin]::Click($x,$y)
        Start-Sleep -Milliseconds 700
        $popup=@([WacWin]::All() | Where-Object {$_.Visible -and $_.Pid -eq $bar.Pid -and $_.Class -match '^Shell.*(Menu|Popup)|^WacOS.*(Menu|Popup)' -and $_.Rect.Height -gt 35 -and $_.Rect.Left -lt 420 -and $_.Rect.Left -gt -300})
        foreach ($item in $popup) {Report-Window "$name popup x=$x" $item}
        if ($pos -eq 20 -and $name -match '^gg-') {
            $glass=$popup | Where-Object {$_.Class -eq 'ShellMenuVidro'} | Select-Object -First 1
            if (!$glass) {throw 'Apple menu glass window did not appear'}
            $im=[Drawing.Bitmap]::new((Clip-Screenshot "$name-apple" $glass.Rect))
            try {
                $samples=@(60,100,140,180,220 | ForEach-Object {$im.GetPixel($im.Width-42,$_).G} | Sort-Object)
                $background=$samples[2]
                $black=0
                $white=0
                for ($yy=20;$yy -lt 52;$yy++) {
                    for ($xx=48;$xx -lt 240;$xx++) {
                        $c=$im.GetPixel($xx,$yy)
                        if ($c.R -lt 24 -and $c.G -lt 24 -and $c.B -lt 24) {$black++}
                        if ($c.R -gt 195 -and $c.G -gt 195 -and $c.B -gt 195) {$white++}
                    }
                }
                Write-Host "$name Apple menu green median=$background black text pixels=$black white text pixels=$white"
                if ($name -eq 'gg-light') {
                    if ($env:QA_EXPECT_DARK -eq 'no' -and ($background -gt 105 -or $black -lt 7)) {throw 'Black text on a dark background did not reproduce on official Build 72'}
                    if ($env:QA_EXPECT_DARK -eq 'yes' -and ($background -lt 133 -or $black -lt 7)) {throw 'Light glass menu did not restore foreground contrast'}
                }
                if ($name -eq 'gg-dark' -and $env:QA_EXPECT_DARK -eq 'yes' -and ($background -gt 115 -or $white -lt 7)) {throw 'Dark theme menu control lost contrast'}
            } finally {$im.Dispose()}
        }
        if ($popup.Count) {
            foreach ($item in $popup | Select-Object -First 3) {
                ColorProfile "$name-$pos-$($item.Class)-$($item.Hwnd.ToInt64())" $item.Rect
            }
        } else {Capture "$name-popup-$pos" $monitor | Out-Null}
        [WacWin]::Tap(27)
        Start-Sleep -Milliseconds 160
    }
}
function LaunchTrial([string]$name) {
    $msg=Wait-Window {$_.Class -eq 'ShellMensagens' -and $_.Pid -eq $script:ShellProc.Id}
    [WacWin]::Command($msg.Hwnd,0x801e)
    $view=Wait-Window {$_.Visible -and ($_.Class -eq 'ShellLaunchpad' -or $_.Class -eq 'ShellSpotlight') -and $_.Rect.Width -gt 100} 8
    Report-Window "$name open" $view
    if (!$view) {throw "$name did not open"}
    Start-Sleep -Seconds 1
    ColorProfile "$name-open" $view.Rect
    [WacWin]::Tap(90);[WacWin]::Tap(90);[WacWin]::Tap(81);[WacWin]::Tap(88);[WacWin]::Tap(88);[WacWin]::Tap(83);[WacWin]::Tap(83)
    Start-Sleep -Seconds 1
    $view=[WacWin]::Read($view.Hwnd)
    ColorProfile "$name-query" $view.Rect
    [WacWin]::Tap(27)
}
function WindowTrial([string]$name,$proc) {
    $a=Wait-Window {$_.Pid -eq $proc.Id -and $_.Visible -and $_.Title -eq 'WacOS QA visible window'} 15
    Report-Window "$name normal" $a
    if (!$a) {throw 'Win32 test window did not open'}
    [void][WacWin]::Focus($a.Hwnd)
    [WacWin]::MoveMouse(940,600)
    Start-Sleep -Milliseconds 850
    Write-Host "$name decorated=$([WacWin]::CustomFrame($a.Hwnd)) region=$([WacWin]::Region($a.Hwnd))"
    [WacWin]::All() | Where-Object {$_.Pid -eq $a.Pid -and $_.Class -match '^MacJanela'} | ForEach-Object {Report-Window "$name overlay" $_}
    $region=[WacWin+Box]::new()
    $region.Left=$a.Rect.Left-12;$region.Top=$a.Rect.Top-12;$region.Right=$a.Rect.Right+12;$region.Bottom=$a.Rect.Top+75
    Capture "$name-titlebar" $region | Out-Null
    $region.Right=$a.Rect.Left+65
    Capture "$name-corner" $region | Out-Null
    [WacWin]::Key(18,$true); [WacWin]::Tap(32); [WacWin]::Key(18,$false)
    [WacWin]::Tap(27)
    Capture "$name-after-menu" $region | Out-Null
    [WacWin]::Command($a.Hwnd,0x0112)
}
$common=@('novidades=0','modo_leve=0','janelas_mac=1','barra_mac_propria=1','cantos_dwm=1','exibir_dock=1','barra_vidro=1','menu_vidro=1','vidro_real=1','vidro_gpu=1')
try {
    ColorWallpaper ([Drawing.Color]::FromArgb(242,243,247))
    if ($mode -eq 'menubar') {
        foreach ($case in @(@('gg-light','liquid_glass=1','golden_gate=1','tema=claro'),@('gg-dark','liquid_glass=1','golden_gate=1','tema=escuro'),@('sequoia','liquid_glass=0','golden_gate=0','tema=claro'))) {
            $themes='HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
            New-Item -Path $themes -Force | Out-Null
            Set-ItemProperty -LiteralPath $themes -Name 'AppsUseLightTheme' -Value ([int]($case[0] -ne 'gg-dark'))
            Set-ShellSettings ($common+$case[1..3])
            $p=Start-Shell
            MenubarTrial $case[0]
            $log=Join-Path $env:WA_QA_BIN 'shell.log'
            if (Test-Path -LiteralPath $log) {Get-Content -LiteralPath $log | Select-String 'vidro real:|menu.*falhou|menu.*erro' | Select-Object -Last 24 | Write-Host}
            Stop-Shell
        }
    }
    if ($mode -eq 'launchpad') {
        foreach ($case in @(@('gg-apps','liquid_glass=1','golden_gate=1','launchpad_estilo=auto'),@('gg-grid','liquid_glass=1','golden_gate=1','launchpad_estilo=classico'),@('sequoia-grid','liquid_glass=0','golden_gate=0','launchpad_estilo=classico'))) {
            Set-ShellSettings ($common+$case[1..3]+@('tema=claro'))
            $p=Start-Shell
            LaunchTrial $case[0]
            Stop-Shell
        }
    }
    if ($mode -eq 'frames') {
        $u=Join-Path $qa 'TitleFixture.cs'
        @'
using System;
using System.Drawing;
using System.Windows.Forms;
static class Program {
    [STAThread] static void Main() {
        var f=new Form{Text="WacOS QA visible window",Bounds=new Rectangle(190,160,580,420),
            StartPosition=FormStartPosition.Manual,BackColor=Color.FromArgb(249,249,252)};
        f.Controls.Add(new Label{Text="Native WinForms fixture",Left=40,Top=45});
        Application.Run(f);
    }
}
'@ | Set-Content -LiteralPath $u -Encoding utf8
        $exe=Join-Path $qa 'TitleFixture.exe'
        $cc="$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe"
        & $cc /nologo /target:winexe "/out:$exe" /reference:System.Windows.Forms.dll /reference:System.Drawing.dll $u
        if ($LASTEXITCODE) {throw 'Fixture compilation failed'}
        $a=Start-Process -FilePath $exe -PassThru
        WindowTrial 'native' $a
        $a.Kill()
        foreach ($case in @(@('golden-gate','liquid_glass=1','golden_gate=1','tema=claro'),@('sequoia','liquid_glass=0','golden_gate=0','tema=claro'),@('no-dwm','liquid_glass=1','golden_gate=1','tema=claro','cantos_dwm=0'))) {
            Set-ShellSettings ($common+$case[1..($case.Length-1)])
            $p=Start-Shell
            $a=Start-Process -FilePath $exe -PassThru
            WindowTrial $case[0] $a
            Stop-Shell
            if (!$a.HasExited) {$a.Kill()}
        }
    }
} finally {
    Stop-Shell
    if ($a -and !$a.HasExited) {$a.Kill()}
}
