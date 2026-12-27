$ErrorActionPreference='Stop'
if ($env:GITHUB_ACTIONS -ne 'true') {throw 'Only on a clean hosted runner'}
$zip="$env:RUNNER_TEMP\wacos.zip"
curl.exe --fail --silent --show-error --location --retry 3 -o $zip 'https://github.com/renzyxreal/WacOS/releases/download/build-74/WacOS-build-74.zip'
if ($LASTEXITCODE -ne 0 -or (Get-FileHash $zip).Hash -ne '4cfba02f8bd5963f474c80afcb88d0c619b8d44b48182f59c9cfd31900d0e032') {throw 'download'}
$dst="$env:LOCALAPPDATA\Programs\WacOS"
$src="$env:RUNNER_TEMP\next"
if (Test-Path $dst) {throw 'Existing install'}
Expand-Archive $zip $dst
New-Item -ItemType Directory "$src\bin","$env:APPDATA\Shell" -Force | Out-Null
@('atualizacao_automatica=0','avisar_atualizacao=0','finder_padrao=0','finder_volta=','dialogo_por_fora=0','explorer=fundo') | Set-Content "$env:APPDATA\Shell\ajustes.txt" -Encoding Ascii
Copy-Item .\instalador\instalar.ps1 $src
$dll="$dst\bin\WacOSGancho.dll"
$shell="$dst\bin\WacOSShell.exe"
Copy-Item $shell,$dll "$src\bin"
(Get-Item "$src\bin\WacOSGancho.dll").LastWriteTime = (Get-Date).AddHours(-1)
'build-probe' | Set-Content "$src\bin\versao.txt" -Encoding Ascii
$beforeHash=(Get-FileHash $shell).Hash
function Main-Shell {
    Get-CimInstance Win32_Process -Filter "Name='WacOSShell.exe'" | Where-Object { $_.CommandLine -notmatch '--' -and $_.ExecutablePath -eq $shell }
}
function Wait-Desktop {
    for ($i=0;$i -lt 30;$i++) {
        $main=@(Main-Shell)
        if ($main.Count -eq 1 -and (Get-Process -Id $main[0].ProcessId).Responding -and (Select-String -Path "$dst\bin\shell.log" -Pattern 'dock:|barra de menus:' -Quiet -ErrorAction SilentlyContinue)) { return $main[0].ProcessId }
        Start-Sleep 1
    }
    Get-Content "$dst\bin\shell.log" -Tail 15 -ErrorAction SilentlyContinue
    throw 'No responsive Shell and Dock'
}
Start-Process $shell -WorkingDirectory "$dst\bin" -WindowStyle Hidden
try {
    $first=Wait-Desktop
    Start-Sleep 4
    "BEFORE Build 74 running, PID $first"
    $hold=[IO.File]::Open($dll,'Open','Read','Read')
    try {
        $child=Start-Process powershell.exe -ArgumentList "-NoProfile -NonInteractive -ExecutionPolicy Bypass -File ""$src\instalar.ps1"" -Atualizar -Silencioso" -PassThru -WindowStyle Hidden -RedirectStandardOutput "$src\out.log" -RedirectStandardError "$src\err.log"
        if (!$child.WaitForExit(90000)) {throw 'Timeout'}
    } finally { $hold.Dispose() }
    Get-Content "$src\err.log" -First 8
    if ($child.ExitCode -eq 0 -or !(Select-String -Path "$src\err.log" -Pattern 'Copy failed' -Quiet)) {throw 'missing copy failure'}
    Start-Sleep 6
    $second=Wait-Desktop
    if ($first -eq $second -or (Get-Process -Id $first -ErrorAction SilentlyContinue)) {throw 'old PID still running'}
    if ((Get-Content "$dst\bin\versao.txt" -First 1) -ne 'build-74' -or (Get-FileHash $shell).Hash -ne $beforeHash) { throw 'failed rollback' }
    "AFTER Build 74 restored, PID $second, responsive, same hash"
    Select-String -Path "$dst\bin\shell.log" -Pattern 'Shell iniciando|dock:|barra de menus:' | Select-Object -First 5 | ForEach-Object Line
} finally {
    Start-Process $shell -ArgumentList '--sair' -WorkingDirectory "$dst\bin" -WindowStyle Hidden
    Start-Sleep 4
}