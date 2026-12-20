param([switch]$InspectOnly)
$ErrorActionPreference='Stop'
$qa=Join-Path $env:RUNNER_TEMP 'wacos-compat'
New-Item -ItemType Directory -Force -Path $qa | Out-Null
Write-Host "Desktop session $([System.Diagnostics.Process]::GetCurrentProcess().SessionId); user $([Environment]::UserName)"
Get-CimInstance Win32_OperatingSystem | Select-Object Caption,Version,BuildNumber,LastBootUpTime | Format-List
Get-CimInstance Win32_VideoController | Select-Object Name,DriverVersion,CurrentHorizontalResolution,CurrentVerticalResolution | Format-Table
Get-Process explorer,dwm -ErrorAction SilentlyContinue | Select-Object ProcessName,Id,SessionId,MainWindowHandle | Format-Table
Write-Host "Word COM registered: $([bool][type]::GetTypeFromProgID('Word.Application'))"
$zip=Join-Path $qa 'wacos72.zip'
$unpack=Join-Path $qa 'official'
if (!(Test-Path -LiteralPath $zip)) {
    curl.exe -fLsS --retry 2 --max-time 150 -o $zip 'https://github.com/renzyxreal/WacOS/releases/download/build-72/WacOS-build-72.zip'
    if ($LASTEXITCODE) {throw 'Official release download failed'}
}
if ((Get-FileHash -LiteralPath $zip).Hash.ToLowerInvariant() -ne '3fef4d5538a50e6f7b7d46170506a14821a928cece3e89d47a845ae6d423cafb') {throw 'Build 72 package digest mismatch'}
if (!(Test-Path -LiteralPath $unpack)) { Expand-Archive -LiteralPath $zip -DestinationPath $unpack }
$shell=Get-ChildItem -LiteralPath $unpack -Recurse -Filter WacOSShell.exe | Select-Object -First 1
if (!$shell) {throw 'Shell executable missing'}
"WA_QA_HOME=$qa" >> $env:GITHUB_ENV
"WA_QA_SHELL=$($shell.FullName)" >> $env:GITHUB_ENV
"WA_QA_BIN=$($shell.DirectoryName)" >> $env:GITHUB_ENV
Get-ChildItem -LiteralPath $unpack -Depth 2 -ErrorAction SilentlyContinue |
    Where-Object {$_.Name -match 'WacOSShell|Janela|Dialogo|Config|Instal|Versao|Setup|WacOSLauncher|rodar'} |
    Select-Object -ExpandProperty FullName | Write-Host
if ($InspectOnly) {
    $p=Start-Process -FilePath $shell.FullName -WorkingDirectory $shell.DirectoryName -WindowStyle Hidden -PassThru
    try {
        Start-Sleep -Seconds 8
        Write-Host "Official Shell pid=$($p.Id) exited=$($p.HasExited)"
        if ($p.HasExited) { Write-Host "Official Shell exit code=$($p.ExitCode)" }
        foreach ($f in @((Join-Path $shell.DirectoryName 'shell.log'),(Join-Path $env:APPDATA 'Shell\shell.log'))) {
            if (Test-Path -LiteralPath $f) { Get-Content -LiteralPath $f -Tail 30 }
        }
        Get-ChildItem -LiteralPath $env:APPDATA -Filter 'Shell' | Select-Object FullName
    } finally {
        if (!$p.HasExited) {
            $quit=Start-Process -FilePath $shell.FullName -ArgumentList '--sair' -WorkingDirectory $shell.DirectoryName -WindowStyle Hidden -PassThru
            if (!$quit.WaitForExit(12000)) { $quit.Kill() }
        }
    }
}