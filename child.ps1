$ErrorActionPreference = 'Stop'
if ($env:TEST_CASE -eq 'incomplete') {
    function robocopy {
        $f="$env:TEST_INSTALL\bin\aaa.txt"
        Set-Content $f 'partial update'
        $script:held=[IO.File]::Open($f,'Open','Read','None')
        throw 'simulated write failure'
    }
}
if ($env:TEST_CASE -eq 'restartError') {
    function robocopy { throw 'original copy failure' }
    function Start-Process {
        if ($args -contains '--sair') { & $args[0] '--sair'; return }
        throw 'simulated restart failure'
    }
}
& "$env:TEST_PACKAGE\instalar.ps1" -Atualizar -Silencioso
exit $LASTEXITCODE