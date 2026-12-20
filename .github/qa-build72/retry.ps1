. "$PSScriptRoot\desktop.ps1"
$ErrorActionPreference='Stop'
$qa=$env:WA_QA_HOME
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class WallpaperFixture {
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern bool SystemParametersInfo(uint action,uint p,string value,uint flags);
}
'@
function RGB([Drawing.Color]$c) { "{0:x2}{1:x2}{2:x2}" -f $c.R,$c.G,$c.B }
function Sample([string]$label,$r) {
    try {
        $png=Clip-Screenshot $label $r
        $pixels=[Drawing.Bitmap]::new($png)
        try {
            $counts=@{}
            for ($y=0;$y -lt $pixels.Height;$y+=8) {
                for ($x=0;$x -lt $pixels.Width;$x+=8) {
                    $k=RGB ($pixels.GetPixel($x,$y))
                    $counts[$k]=1+[int]$counts[$k]
                }
            }
            Write-Host "$label colors $((($counts.GetEnumerator() | Sort-Object Value -Descending | Select-Object -First 8 | ForEach-Object {'{0}={1}' -f $_.Name,$_.Value}) -join ', '))"
        } finally {$pixels.Dispose()}
    } catch { Write-Host "$label capture unavailable: $_" }
}
function Wallpaper([string]$name,[Drawing.Color]$c) {
    $p=Join-Path $qa "$name.bmp"
    $b=[Drawing.Bitmap]::new(1280,800)
    $g=[Drawing.Graphics]::FromImage($b)
    try {$g.Clear($c);$b.Save($p,[Drawing.Imaging.ImageFormat]::Bmp)} finally {$g.Dispose();$b.Dispose()}
    if (![WallpaperFixture]::SystemParametersInfo(20,0,$p,3)) {throw "Could not set temporary guest wallpaper $name"}
}
Set-ShellSettings @('modo_leve=0','liquid_glass=1','vidro_real=1','vidro_gpu=1','vidro_tinta=0.48','menu_vidro=1','janelas_mac=0')
$screen=[WacWin]::Screen([IntPtr]::Zero).Screen
try {
    Wallpaper 'bright' ([Drawing.Color]::FromArgb(228,97,60))
    Start-Sleep -Seconds 2
    Sample 'before-shell-bright' $screen
    $s=Start-Shell
    $log=Join-Path $env:WA_QA_BIN 'shell.log'
    for ($second=0;$second -le 132;$second+=6) {
        $dock=Wait-Window {$_.Class -eq 'ShellDockFundo' -and $_.Visible} 2
        if ($dock) {Sample "glasstime-$second-dock" $dock.Rect}
        if ($second -eq 30) {Wallpaper 'blue' ([Drawing.Color]::FromArgb(42,145,223))}
        if (Test-Path -LiteralPath $log) {
            $state=@(Get-Content -LiteralPath $log | Select-String 'vidro real: (a captura não respondeu|tentando a captura|ligado$|desligado$|nenhuma janela|pronto|captura recusada|montado|fundo com)')
            Write-Host "capture retry checkpoints at $second seconds"
            $state | Select-Object -Last 14 | Write-Host
        }
        if ($second -lt 132) {Start-Sleep -Seconds 6}
    }
} finally {Stop-Shell}
