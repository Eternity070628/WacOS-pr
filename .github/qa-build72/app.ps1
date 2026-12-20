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
    $info.roots=@($installed)+$info.roots+@("$env:ProgramFiles", "${env:ProgramFiles(x86)}","$env:LOCALAPPDATA${"\ "}app")
}
$i=Start-Process -FilePath $setup -ArgumentList $info.args -WindowStyle Hidden -PassThru
if (!$i.WaitForExit(90000)) { $i.Kill();throw "$target installer exceeded 90 seconds" }
Write-Host "Verified $target installer exit=$($i.ExitCode)"
$files=@(foreach ($root in $info.roots) {
 if (Test-Path -LiteralPath $root) {Get-ChildItem -LiteralPath $root -Recurse -Depth 4 -File -Filter *.exe -ErrorAction SilentlyContinue}
})
$app=$files | Where-Object {$_.Name -match $info.app} | Select-Object -First 1
if (!$app) {
    $expanded=Join-Path $qa "$target-expanded"
    if ($target -ne 'warp') {
        & 7z.exe x $setup "-o$expanded" -y | Select-Object -Last 4 | Write-Host
        $inner=Get-ChildItem -LiteralPath $expanded -Recurse -File -ErrorAction SilentlyContinue | Where-Object {$_.Name -match 'app-64.*\.7z$'} | Select-Object -First 1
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
    $probe=Start-Process -FilePath $bin -WorkingDirectory $app.DirectoryName -PassThru
    $until=[DateTime]::UtcNow.AddSeconds(38)
    do {
        $sample=AppWindow
        $pinPosition=if ($sample) { [WacWin]::DockIcon($dock.Hwnd,$sample.Hwnd) } else { -1 }
        if ($pinPosition -lt 0) {Start-Sleep -Milliseconds 400}
    } while ($pinPosition -lt 0 -and [DateTime]::UtcNow -lt $until)
    if ($pinPosition -lt 0) {throw "$target direct control launch did not yield a known Dock-icon coordinate"}
    Write-Host "$target direct control position=$pinPosition window=$($sample.Hwnd)"
    foreach ($m in @(Get-Process -Name $processName -ErrorAction SilentlyContinue | Where-Object {$_.Path -eq $bin})) {
        $m.Kill();$m.WaitForExit(7000) | Out-Null
    }
    Start-Sleep -Seconds 3
    $dock=[WacWin]::Read($dock.Hwnd)
    $glass=[WacWin]::Read($glass.Hwnd)
    Report-Window "$target prelaunch Dock" $dock
    Report-Window "$target prelaunch glass" $glass
    $screen=[WacWin]::Screen($dock.Hwnd).Screen
    $area=$glass.Rect
    $area.Left=[Math]::Max($screen.Left,$area.Left-45)
    $area.Right=[Math]::Min($screen.Right,$area.Right+45)
    $area.Top=[Math]::Max($screen.Top,$area.Top-85)
    $area.Bottom=[Math]::Min($screen.Bottom,$area.Bottom)
    Clip-Screenshot "$target-before" $area | Out-Null
    $px=$dock.Rect.Left+($pinPosition -band 0xffff)
    $py=$dock.Rect.Top+($pinPosition -shr 16)
    Report-Window "$target click target $px,$py" ([WacWin]::At($px,$py))
    [WacWin]::Click($px,$py)
    [WacWin]::MoveMouse($px,$area.Top-45)
    $until=[DateTime]::UtcNow.AddSeconds(28)
    do {$w=AppWindow;if (!$w) {Start-Sleep -Milliseconds 350}} while (!$w -and [DateTime]::UtcNow -lt $until)
    if (!$w) {
        $ids=@(Get-Process -Name $processName -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Id)
        Write-Host "$target process ids after actual click $ids"
        Clip-Screenshot "$target-unavailable" $screen | Out-Null
        throw "$target did not present a window after the test clicked its pin"
    }
    Report-Window "$target launched" $w
    foreach ($dt in 1,4,9) {
        Start-Sleep -Seconds $dt
        $w=AppWindow
        if ($w) {
            $pos=[WacWin]::DockIcon($dock.Hwnd,$w.Hwnd)
            $pinExists=[bool]((Get-Content -LiteralPath $cfg) | Where-Object {$_ -match [regex]::Escape($info.name)})
            Write-Host "$target checkpoint plus $dt seconds Dock lookup=$pos pinPersisted=$pinExists"
            Clip-Screenshot "$target-after-$dt" $area | Out-Null
        }
    }
    if ($w) {[WacWin]::Close($w.Hwnd)}
    Start-Sleep -Seconds 3
    Clip-Screenshot "$target-after-close" $area | Out-Null
    Write-Host "$target final pins: $((Get-Content -LiteralPath $cfg)-join ' || ')"
} finally {
    Stop-Shell
    $log=Join-Path $env:WA_QA_BIN 'shell.log'
    if (Test-Path -LiteralPath $log) {Get-Content -LiteralPath $log | Select-String 'dock: .*fixos|warp|YouTube Music|desligamento|ícone' | Select-Object -Last 35 | Write-Host}
}
