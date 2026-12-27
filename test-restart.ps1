$ErrorActionPreference = 'Stop'
if (!(Test-Path Env:RUNNER_TEMP) -or $env:GITHUB_ACTIONS -ne 'true') { throw 'Only run on a clean Windows CI runner' }
$homeDir = Join-Path $env:RUNNER_TEMP 'update-test'
$env:LOCALAPPDATA = Join-Path $homeDir 'Local'
$dst = Join-Path $env:LOCALAPPDATA 'Programs\WacOS'
$src = Join-Path $homeDir 'package'
New-Item -ItemType Directory "$dst\bin","$src\bin" -Force | Out-Null
$env:TEST_INSTALL = $dst
$env:TEST_PACKAGE = $src
$probe = "$homeDir\Probe.exe"
Add-Type -OutputAssembly $probe -OutputType WindowsApplication -TypeDefinition @'
using System;
using System.IO;
using System.Diagnostics;
using System.Threading;
public class App {
    public static void Main(string[] argv) {
        string name = Process.GetCurrentProcess().ProcessName;
        string dir = Environment.GetEnvironmentVariable("TEST_INSTALL");
        string stop = "Local\\CI_Update_" + name;
        if (Array.IndexOf(argv, "--desfazer-janelas") >= 0) return;
        if (Array.IndexOf(argv, "--sair") >= 0) { using (var signal=EventWaitHandle.OpenExisting(stop)) {signal.Set();} return; }
        using (var quit = new EventWaitHandle(false,EventResetMode.AutoReset,stop)) {
        File.AppendAllText(Path.Combine(dir, name + ".starts"), File.ReadAllText(Path.Combine(dir, "bin", "versao.txt")).Trim() + ";" + Environment.GetEnvironmentVariable("WACOS_UPDATE_RECOVERY") + ";" + Environment.CurrentDirectory + Environment.NewLine);
        quit.WaitOne(150000);
        }
    }
}
'@
function Wait-App([string]$name) {
    for ($i=0;$i -lt 50;$i++) {
        if ((Test-Path "$dst\$name.starts") -and (Get-Process -Name $name -ErrorAction SilentlyContinue)) {return}
        Start-Sleep -Milliseconds 100
    }
    throw "App not ready: $name"
}
function Stop-Probes {
    foreach ($p in Get-Process -Name WacOSShell,WacOSTitleBars,WacOSNotes,WacOSFinder -ErrorAction SilentlyContinue) {
        if ($p.Path -like "$dst\bin\*") { Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue }
    }
    Start-Sleep -Milliseconds 300
}
function Invoke-Case([string]$case,[string]$app='WacOSShell') {
    Stop-Probes
    $env:WACOS_UPDATE_RECOVERY = $null
    $env:TEST_CASE = $case
    Get-ChildItem $dst -File | Where-Object Extension -in '.starts','.stop' | Remove-Item
    'build-old' | Set-Content "$dst\bin\versao.txt" -Encoding Ascii
    'build-new' | Set-Content "$src\bin\versao.txt" -Encoding Ascii
    'old' | Set-Content "$dst\bin\WacOSGancho.dll"
    'new replacement' | Set-Content "$src\bin\WacOSGancho.dll"
    'old' | Set-Content "$dst\bin\aaa.txt"
    'new content' | Set-Content "$src\bin\aaa.txt"
    'barras' | Set-Content "$dst\modo.txt"
    foreach ($n in 'WacOSShell','WacOSTitleBars','WacOSNotes','WacOSFinder') { Copy-Item $probe "$dst\bin\$n.exe" -Force }
    Copy-Item $probe "$src\bin\WacOSShell.exe" -Force
    if ($case -eq 'baseline') { Copy-Item .\baseline.ps1 "$src\instalar.ps1" -Force }
    else { Copy-Item .\instalador\instalar.ps1 "$src\instalar.ps1" -Force }
    if ($app) {
        $original = Start-Process "$dst\bin\$app.exe" -PassThru -WorkingDirectory "$dst\bin" -WindowStyle Hidden
        Wait-App $app
    }
    if ($case -in 'precheck','resident') {
        $n=if ($case -eq 'precheck') {'WacOSNotes'} else {'WacOSFinder'}
        Start-Process "$dst\bin\$n.exe" -WorkingDirectory "$dst\bin" -WindowStyle Hidden
        Wait-App $n
    }
    if ($case -eq 'cooldown') { $env:WACOS_UPDATE_RECOVERY = $script:stamp }
    if ($case -eq 'expired') { $env:WACOS_UPDATE_RECOVERY = 'build-new|1' }
    if ($case -eq 'different') { $env:WACOS_UPDATE_RECOVERY = "other|$([DateTime]::UtcNow.AddMinutes(5).Ticks)" }
    $lock=$null
    if ($case -in 'baseline','locked','off','bars','backup') {
        $share=if ($case -eq 'backup') {[IO.FileShare]::None} else {[IO.FileShare]::Read}
        $lock=[IO.File]::Open("$dst\bin\WacOSGancho.dll",'Open','Read',$share)
    }
    try {
        $ps = Start-Process powershell.exe -ArgumentList '-NoProfile -NonInteractive -ExecutionPolicy Bypass -File .\child.ps1' -PassThru -WindowStyle Hidden -RedirectStandardOutput "$homeDir\$case.out" -RedirectStandardError "$homeDir\$case.err"
        # Keep the process handle open until the exit code was collected (Windows PowerShell 5.1).
        $null=$ps.Handle
        if (!$ps.WaitForExit(55000)) { throw 'Timeout' }
        $rc=$ps.ExitCode
        if ($null -eq $rc) { throw 'missing process status' }
    } finally { if($lock){$lock.Dispose()} }
    Start-Sleep -Milliseconds 1050
    $errText=Get-Content "$homeDir\$case.err" -Raw
    $starts=@(Get-Content "$dst\$app.starts" -ErrorAction SilentlyContinue)
    $running=@(Get-Process WacOSShell,WacOSTitleBars -ErrorAction SilentlyContinue)
    $version=Get-Content "$dst\bin\versao.txt" -First 1
    "CASE $case exit=$rc running=$($running.Count) starts=$($starts.Count) version=$version"
    $success=$case -in 'success','expired','different'
    if (($rc -eq 0) -ne $success) {throw "exit mismatch $errText"}
    if ($case -in 'baseline','locked','bars','off' -and $errText -notmatch 'Copy failed') {throw "No copy error: $errText"}
    if ($case -eq 'incomplete' -and $errText -notmatch 'Rollback incomplete') {throw "No rollback error: $errText"}
    if ($case -eq 'cooldown' -and $errText -notmatch 'Waiting to retry') {throw "No cooldown: $errText"}
    if ($case -eq 'restartError' -and $errText -notmatch 'original copy failure') {throw "Lost original error: $errText"}
    if ($success -ne ($version -eq 'build-new')) {throw "Wrong installed version: $version"}
    if ($case -in 'baseline','locked','bars','off' -and (Get-Content "$dst\bin\aaa.txt") -ne 'old') {throw 'rollback failed'}
    if ($case -in 'baseline','off','incomplete','restartError') {
        if ($running.Count -ne 0) {throw 'unexpected running shell'}
    } elseif ($case -in 'cooldown','precheck') {
        if ($running.Count -ne 1 -or $running[0].Id -ne $original.Id -or $starts.Count -ne 1) {throw 'changed active process'}
    } else {
        if ($running.Count -ne 1 -or $running[0].Id -eq $original.Id -or $running[0].Name -ne $app -or $starts.Count -ne 2) {throw "restart mismatch: $errText"}
        $v,$tag,$wd=$starts[-1].Split(';')
        if ($v -ne $version -or $wd -ne "$dst\bin") {throw "Wrong target $($starts[-1])"}
        if ($case -eq 'locked') {
            if ($tag -notlike 'build-new|*') { throw 'missing retry protection' }
            $script:stamp=$tag
        }
    }
}
try {
    Invoke-Case baseline
    Invoke-Case locked
    Invoke-Case cooldown
    Invoke-Case off ''
    Invoke-Case bars WacOSTitleBars
    foreach ($scenario in 'backup','resident','incomplete','restartError','precheck','expired','different','success') {Invoke-Case $scenario}
} finally {Stop-Probes}
