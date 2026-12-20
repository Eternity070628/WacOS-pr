$ErrorActionPreference='Stop'
for ($attempt=1;$attempt -le 4;$attempt++) {
    Write-Host "Edge comparison launch $attempt"
    $previous=@(Get-CimInstance Win32_Process -Filter "Name='msedge.exe'" | Where-Object {$_.CommandLine -like "*$env:WA_QA_HOME*edge-profile*"})
    foreach ($p in $previous) {Stop-Process -Id $p.ProcessId -Force -ErrorAction SilentlyContinue}
    Start-Sleep -Seconds 1
    $sub=New-Item -ItemType Directory -Force -Path (Join-Path $env:WA_QA_HOME "launch-$attempt")
    & "$PSScriptRoot\edge.ps1"
    Get-ChildItem -LiteralPath $env:WA_QA_HOME -Filter 'edge-*.png' | Move-Item -Destination $sub.FullName -Force
}