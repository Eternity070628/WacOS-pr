. "$PSScriptRoot\desktop.ps1"
$ErrorActionPreference='Stop'
$qa=$env:WA_QA_HOME
$as=Join-Path $qa 'EditFixture.cs'
@'
using System.Drawing;
using System.Windows.Forms;
using System;
static class Program {
    [STAThread] static void Main() {
        var form=new Form{Text="WacOS QA typing",StartPosition=FormStartPosition.Manual,Bounds=new Rectangle(160,140,520,360)};
        var edit=new TextBox{Multiline=true,Dock=DockStyle.Fill,Text="Cursor visibility while typing"};
        form.Controls.Add(edit);
        Application.Run(form);
    }
}
'@ | Set-Content -LiteralPath $as -Encoding utf8
$csc="$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe"
$target=Join-Path $qa 'EditFixture.exe'
& $csc /nologo /target:winexe "/out:$target" /reference:System.Windows.Forms.dll /reference:System.Drawing.dll $as
if ($LASTEXITCODE) {throw 'Could not build the editor'}
$native=[WacWin]::GetMouseVanish()
Write-Host "Remote system initial Hide pointer while typing=$native"
function TestTyping([string]$mode) {
    $e=Wait-Window {$_.Visible -and $_.Title -eq 'WacOS QA typing'} 15
    if (!$e) {throw 'No text-edit control was available'}
    Report-Window "$mode fixture" $e
    $x=$e.Client.Left+105
    $y=$e.Client.Top+70
    Write-Host "$mode preference=$([WacWin]::GetMouseVanish()) letters $([WacWin]::KeyTrace($e.Hwnd,$x,$y,65))"
    Write-Host "$mode preference=$([WacWin]::GetMouseVanish()) backspace $([WacWin]::KeyTrace($e.Hwnd,$x,$y,8))"
}
try {
    $app=Start-Process -FilePath $target -PassThru
    Start-Sleep -Seconds 2
    if ($native -ge 0) {TestTyping 'native-default'}
    foreach ($v in $false,$true) {
        if (![WacWin]::SetMouseVanish($v)) {Write-Host "Could not set guest mouse-vanish $v"}
        if ([WacWin]::GetMouseVanish() -ne [int]$v) {Write-Host 'Guest pointer preference was not changed'}
        foreach ($round in 1..5) {TestTyping "native-$v-$round"}
    }
    Set-ShellSettings @('janelas_mac=1','barra_mac_propria=1','liquid_glass=1','golden_gate=1')
    $s=Start-Shell
    if ($native -ge 0) {[void][WacWin]::SetMouseVanish([bool]$native);TestTyping 'build72-default'}
    foreach ($v in $false,$true) {
        [void][WacWin]::SetMouseVanish($v)
        foreach ($round in 1..5) {TestTyping "build72-$v-$round"}
    }
} finally {
    Stop-Shell
    if ($native -ge 0) {[void][WacWin]::SetMouseVanish([bool]$native)}
    if ($app -and !$app.HasExited) {$app.Kill()}
}
