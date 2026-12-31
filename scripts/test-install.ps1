$ErrorActionPreference = 'Stop'
$folder = Join-Path $env:TEMP "presentlib-$([guid]::NewGuid())"
$before = [Environment]::GetEnvironmentVariable('Path','User')
if (Test-Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{A5897475-638C-4419-98C3-71A81A4B29CC}_is1') { throw 'Existing installation' }
function RunSetup($file, $options) {
    $result = Start-Process $file -ArgumentList "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART $options" -Wait -PassThru
    if ($result.ExitCode) { throw "Setup failed $($result.ExitCode)" }
}
try {
    foreach ($attempt in 1,2) {
        RunSetup $args[0] ('/DIR="' + $folder + '"')
        $userPath = [Environment]::GetEnvironmentVariable('Path','User')
        if (@($userPath.Split(';') | Where-Object { $_ -eq $folder }).Count -ne 1) { throw 'PATH entry missing or duplicated' }
        $env:Path = $userPath + ';' + [Environment]::GetEnvironmentVariable('Path','Machine')
        if ((Get-Command presentlib).Source -ne "$folder\presentlib.exe") { throw 'Incorrect CLI path' }
        presentlib --version
        if ($LASTEXITCODE) { throw 'Version failed' }
    }
    presentlib build examples/hello.html --strict -o "$folder\hello.pptx"
    if ($LASTEXITCODE) { throw 'Build failed' }
    Remove-Item -LiteralPath "$folder\hello.pptx"
} finally {
    if (Test-Path "$folder\unins000.exe") { RunSetup "$folder\unins000.exe" '' }
    if (Test-Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{A5897475-638C-4419-98C3-71A81A4B29CC}_is1') { throw 'Uninstall entry remains' }
    if (Test-Path $folder) { throw 'Installation directory still present' }
    if ($before -cne [Environment]::GetEnvironmentVariable('Path','User')) { throw 'PATH differs after uninstall' }
    'Uninstall restored PATH and removed install directory'
}
