. "$PSScriptRoot\desktop.ps1"
$ErrorActionPreference='Stop'
$qa=$env:WA_QA_HOME
$target=$env:WA_QA_APP
$info=switch ($target) {
 'warp' { @{url='https://app.warp.dev/download/windows?version=v0.2026.11.18.08.17.stable_04&arch=x86_64';sha='b902f7be625dc2b45a3330f170f8d6aef08e3457a7088ec237e83478bb4b66fa';name='Warp';args="/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /CURRENTUSER /DIR=""$qa\Warp"""; app='(?i)^warp(-terminal)?\.exe$'; roots=@("$qa\Warp","$env:LOCALAPPDATA\Programs\Warp","$env:LOCALAPPDATA\warp")} }
 'ytm' { @{url='https://github.com/ytmdesktop/ytmdesktop/releases/download/v2.1.0/YouTube.Music.Desktop.App-2.1.0.Setup.exe';sha='98c31b86946f89fda70c5a86e7ec1a7b4fe0a54f1f048e5d2cd072eec59b765d';name='YouTube Music Desktop App';args='/S';app='(?i)^(YouTube Music Desktop App|youtube.music.desktop.app|ytmdesktop)\.exe$'; roots=@("$env:LOCALAPPDATA\Programs\youtube-music-desktop-app","$env:LOCALAPPDATA\Programs","$env:LOCALAPPDATA\ytmdesktop")} }
 'pear' { @{url='https://github.com/pear-devs/pear-desktop/releases/download/v3.12.1/YouTube-Music-3.12.1.exe';sha='ddc87114ff31a7441fc1536e521a342eabcc7cd347ddfb720d899f1e030aa377';name='YouTube Music';args='/S';app='(?i)^(youtube.music|youtube.music.desktop|pear.desktop|youtube music desktop app)\.exe$'; roots=@("$env:LOCALAPPDATA\Programs","$env:LOCALAPPDATA\youtube-music","$env:ProgramFiles\YouTube Music")} }
}
if (!$info) {throw "Unknown test app $target"}
$setup=Join-Path $qa "$target-setup.exe"
curl.exe -fLsS --retry 2 --max-time 160 -o $setup $info.url
if ($LASTEXITCODE -or (Get-FileHash -LiteralPath $setup).Hash.ToLowerInvariant() -ne $info.sha) {throw "$target installer integrity check failed"}
$installed=Join-Path $qa "$target-app"
if ($target -ne 'warp') {
    $info.args="/S /D=$installed"
    $info.roots=@($installed)+$info.roots
}
$i=Start-Process -FilePath $setup -ArgumentList $info.args -WindowStyle Hidden -PassThru
if (!$i.WaitForExit(21000)) { $i.Kill(); $i.WaitForExit(5000) | Out-Null; Write-Host 'Guest installer did not finish; trying the published package contents' }
Write-Host "Verified $target installer exit=$($i.ExitCode)"
$files=@(foreach ($root in $info.roots) {
 if (Test-Path -LiteralPath $root) {Get-ChildItem -LiteralPath $root -Recurse -Depth 4 -File -Filter *.exe -ErrorAction SilentlyContinue}
})
$app=$files | Where-Object {$_.Name -match $info.app} | Select-Object -First 1
if (!$app) {
    $expanded=Join-Path $qa "$target-expanded"
    if ($target -ne 'warp') {
        & 7z.exe x $setup "-o$expanded" -y | Select-Object -Last 4 | Write-Host
        Get-ChildItem -LiteralPath $expanded -Recurse -File | Select-Object -First 24 | ForEach-Object {Write-Host "Package entry: $($_.Name) ($($_.Length) bytes)"}
        $inner=Get-ChildItem -LiteralPath $expanded -Recurse -File -ErrorAction SilentlyContinue | Where-Object {$_.Name -match '(?i)(app.*\.(7z|zip)|\.nupkg|\.nsis\.7z|full\.7z)$'} | Select-Object -First 1
        if ($inner) { & 7z.exe x $inner.FullName "-o$installed" -y | Select-Object -Last 4 | Write-Host }
        foreach ($root in @($expanded,$installed)) {
            if (!$app -and (Test-Path -LiteralPath $root)) {
                $app=Get-ChildItem -LiteralPath $root -Recurse -File -Filter *.exe | Where-Object {$_.Name -match $info.app} | Select-Object -First 1
            }
        }
    }
    if (!$app) {Write-Host "Relevant install directories: $($files | Where-Object {$_.FullName -match 'YouTube|Pear|music'} | Select-Object -First 20 -ExpandProperty FullName)"}
    if (!$app) {throw "No identifiable installed executable for $target"}
}
Write-Host "$target exe=$($app.FullName) version=$($app.VersionInfo.ProductVersion)"
$bin=$app.FullName
$processName=$app.BaseName
$matching=@(Get-Process -Name $processName -ErrorAction SilentlyContinue | Where-Object {$_.Path -eq $bin})
foreach ($m in $matching) { $m.Kill();$m.WaitForExit(7000) | Out-Null}
$shortcut=Join-Path $qa "$($info.name).lnk"
$link=(New-Object -ComObject WScript.Shell).CreateShortcut($shortcut)
$link.TargetPath=$bin
$link.WorkingDirectory=$app.DirectoryName
$link.Save()
Set-ShellSettings @('liquid_glass=1','modo_leve=0','ocultar=0','dock_pulo_mac=1','animar_abertura=1','ampliacao=0')
$cfg=Join-Path $env:APPDATA 'Shell\dock.txt'
$pinLine=($bin.ToLowerInvariant(),$shortcut,$info.name,$bin) -join [char]9
Set-Content -LiteralPath $cfg -Value $pinLine -Encoding utf8
function AppWindow {
 $ids=@(Get-Process -Name $processName -ErrorAction SilentlyContinue | Where-Object {$_.Path -eq $bin} | Select-Object -ExpandProperty Id)
 [WacWin]::All() | Where-Object {$_.Visible -and $ids -contains $_.Pid -and $_.Rect.Width -gt 150 -and $_.Rect.Height -gt 120} | Select-Object -First 1
}
try {
    $shell=Start-Shell
    $dock=Wait-Window {$_.Visible -and $_.Class -eq 'ShellDock'}
    $glass=Wait-Window {$_.Visible -and $_.Class -eq 'ShellDockFundo'}
    if (!$dock -or !$glass) {throw 'Dock or its background did not open'}
    Report-Window "$target prelaunch Dock" $dock
    Report-Window "$target prelaunch glass" $glass
    $screen=[WacWin]::Screen($dock.Hwnd).Screen
    $area=$glass.Rect
    $area.Left=[Math]::Max($screen.Left,$area.Left-45)
    $area.Right=[Math]::Min($screen.Right,$area.Right+45)
    $area.Top=[Math]::Max($screen.Top,$area.Top-85)
    $area.Bottom=[Math]::Min($screen.Bottom,$area.Bottom)
    Clip-Screenshot "$target-before" $area | Out-Null
    $margin=[int]([Math]::Max(0,$glass.Rect.Height-63)/5)
    $px=$glass.Rect.Left+138+$margin
    $py=$area.Bottom-36
    function Report-Icon([string]$label) {
        $roi=[WacWin+Box]::new()
        $roi.Left=$px-15; $roi.Top=$py-15; $roi.Right=$px+15; $roi.Bottom=$py+15
        $png=Clip-Screenshot "$env:WA_QA_APP-$label-center" $roi
        $b=[Drawing.Bitmap]::new($png)
        try {
            $bright=0
            for ($y=0;$y -lt $b.Height;$y++) { for ($x=0;$x -lt $b.Width;$x++) {
                $c=$b.GetPixel($x,$y)
                if ([Math]::Max($c.R,[Math]::Max($c.G,$c.B)) -gt 135) {$bright++}
            }}
            Write-Host "$env:WA_QA_APP $label icon bright pixels=$bright"
        } finally {$b.Dispose()}
    }
    Report-Icon 'before'
    Report-Window "$target click target $px,$py" ([WacWin]::At($px,$py))
    [WacWin]::Click($px,$py)
    [WacWin]::MoveMouse($px,$area.Top-45)
    function Live-AppIds {
        @(Get-Process -Name $processName -ErrorAction SilentlyContinue | Where-Object {$_.Path -eq $bin} | Select-Object -ExpandProperty Id)
    }
    $until=[DateTime]::UtcNow.AddSeconds(14)
    do {$ids=@(Live-AppIds);if (!$ids) {Start-Sleep -Milliseconds 300}} while (!$ids -and [DateTime]::UtcNow -lt $until)
    Write-Host "$target actual pinned-click process started=$([bool]$ids)"
    if (!$ids) {
        Start-Process -FilePath $bin -WorkingDirectory $app.DirectoryName -ArgumentList '--disable-gpu --enable-logging=stderr' -PassThru | Out-Null
        Start-Sleep -Seconds 4
        $ids=@(Live-AppIds)
        Write-Host "$target isolated direct comparator process started=$([bool]$ids)"
    }
    if (!$ids) {throw 'No target process started'}
    foreach ($dt in 1,4,9) {
        Start-Sleep -Seconds $dt
        $ids=@(Live-AppIds)
        $w=AppWindow
        Report-Window "$target visible app window" $w
        [WacWin]::All() | Where-Object {$ids -contains $_.Pid -and $_.Class -eq 'Chrome_WidgetWin_1'} | ForEach-Object {Report-Window "$target Electron window" $_}
        $pos=if ($w) { [WacWin]::DockIcon($dock.Hwnd,$w.Hwnd) } else {-1}
        $pinExists=[bool]((Get-Content -LiteralPath $cfg) | Where-Object {$_ -match [regex]::Escape($info.name)})
        Write-Host "$target +${dt}s processCount=$($ids.Count) Dock lookup=$pos pinPersisted=$pinExists"
        Clip-Screenshot "$target-after-$dt" $area | Out-Null
    }
    if ($w) {[WacWin]::Close($w.Hwnd)}
    foreach ($pidToStop in @(Live-AppIds)) {Stop-Process -Id $pidToStop -ErrorAction SilentlyContinue}
    Start-Sleep -Seconds 4
    Clip-Screenshot "$target-after-close" $area | Out-Null
    Write-Host "$target final pins: $((Get-Content -LiteralPath $cfg)-join ' || ')"
} finally {
    Stop-Shell
    $log=Join-Path $env:WA_QA_BIN 'shell.log'
    if (Test-Path -LiteralPath $log) {Get-Content -LiteralPath $log | Select-String 'dock: .*fixos|warp|YouTube Music|desligamento|ícone' | Select-Object -Last 35 | Write-Host}
}
