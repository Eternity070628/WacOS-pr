Add-Type -Path "$PSScriptRoot\WacWin.cs"
Add-Type -AssemblyName System.Drawing
[void][WacWin]::SetThreadDpiAwarenessContext([IntPtr](-4))

function Wait-Window($predicate,[int]$Seconds=12) {
    $until=[DateTime]::UtcNow.AddSeconds($Seconds)
    do {
        $w=[WacWin]::All() | Where-Object $predicate | Select-Object -First 1
        if ($w) { return $w }
        Start-Sleep -Milliseconds 250
    } while ([DateTime]::UtcNow -lt $until)
}
function Report-Window([string]$label,$w) {
    if ($null -eq $w) { Write-Host "$label absent" } else { Write-Host "$label $($w.ToString())" }
}
function Set-ShellSettings([string[]]$Lines) {
    $cfg=Join-Path $env:APPDATA 'Shell'
    New-Item -ItemType Directory -Path $cfg -Force | Out-Null
    Set-Content -LiteralPath (Join-Path $cfg 'modo.txt') -Value 'completo' -Encoding utf8
    Set-Content -LiteralPath (Join-Path $cfg 'ajustes.txt') -Value (@('atualizar_auto=0','novidades=0','widget_mesa=0')+$Lines) -Encoding utf8
}
function Start-Shell {
    $script:ShellProc=Start-Process -FilePath $env:WA_QA_SHELL -WorkingDirectory $env:WA_QA_BIN -WindowStyle Hidden -PassThru
    $msg=Wait-Window {$_.Class -eq 'ShellMensagens' -and $_.Pid -eq $script:ShellProc.Id}
    if (!$msg) {throw 'No WacOS Shell message window'}
    $null=Wait-Window {$_.Class -eq 'ShellDock' -and $_.Visible}
    Start-Sleep -Seconds 3
    return $script:ShellProc
}
function Stop-Shell {
    if (!$script:ShellProc -or $script:ShellProc.HasExited) {return}
    $p=Start-Process -FilePath $env:WA_QA_SHELL -WorkingDirectory $env:WA_QA_BIN -ArgumentList '--sair' -WindowStyle Hidden -PassThru
    if (!$p.WaitForExit(10000)) { $p.Kill() }
    if (!$script:ShellProc.WaitForExit(10000)) { $script:ShellProc.Kill() }
}
function Clip-Screenshot([string]$name,$r) {
    if (!$r -or $r.Width -le 0 -or $r.Height -le 0) {return}
    $file=Join-Path $env:WA_QA_HOME "$name.png"
    $b=[Drawing.Bitmap]::new($r.Width,$r.Height)
    $g=[Drawing.Graphics]::FromImage($b)
    try {
        $g.CopyFromScreen($r.Left,$r.Top,0,0,$b.Size)
        $b.Save($file,[Drawing.Imaging.ImageFormat]::Png)
        return $file
    } finally { $g.Dispose(); $b.Dispose() }
}