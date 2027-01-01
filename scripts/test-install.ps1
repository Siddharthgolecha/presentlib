param(
    [Parameter(Mandatory, Position=0)][string]$Installer,
    [string]$PreviousInstaller,
    [string]$PreviousVersion = '0.11.0'
)

$ErrorActionPreference = 'Stop'
$expectedVersion = (cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json).packages |
    Where-Object name -eq 'presentlib-cli' | Select-Object -ExpandProperty version
if (!$expectedVersion) { throw 'Cannot determine workspace CLI version' }
$folder = Join-Path $env:TEMP "presentlib-$([guid]::NewGuid())"
$processPath = $env:Path
$before = [Environment]::GetEnvironmentVariable('Path','User')
$registration = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{A5897475-638C-4419-98C3-71A81A4B29CC}_is1'
if (Test-Path -LiteralPath $registration) { throw 'Existing installation' }
function RunSetup($file, $options) {
    $result = Start-Process $file -ArgumentList "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART $options" -Wait -PassThru
    if ($result.ExitCode) { throw "Setup failed $($result.ExitCode)" }
}
function CheckInstall($version) {
    $installed = Get-ItemProperty -LiteralPath $registration
    if ($installed.DisplayVersion -cne $version -or $installed.InstallLocation.TrimEnd('\') -ne $folder) {
        throw "Incorrect installer registration for $version"
    }
    $userPath = [Environment]::GetEnvironmentVariable('Path','User')
    if (@($userPath.Split(';') | Where-Object { $_ -eq $folder }).Count -ne 1) { throw 'PATH entry missing or duplicated' }
    $env:Path = $userPath + ';' + [Environment]::GetEnvironmentVariable('Path','Machine')
    if ((Get-Command presentlib).Source -ne "$folder\presentlib.exe") { throw 'Incorrect CLI path' }
    $actual = presentlib --version
    if ($LASTEXITCODE -or $actual -cne "presentlib $version") {
        throw "Expected presentlib $version, received $actual"
    }
    $actual
}
try {
    $directoryOption = '/DIR="' + $folder + '"'
    $source = Join-Path $folder 'project.html'
    $css = Join-Path $folder 'hello.css'
    if ($PreviousInstaller) {
        RunSetup $PreviousInstaller $directoryOption
        CheckInstall $PreviousVersion
        Copy-Item examples/hello.html $source
        Copy-Item examples/hello.css $css
        $directoryOption = ''
    }
    foreach ($attempt in 1,2) {
        RunSetup $Installer $directoryOption
        CheckInstall $expectedVersion
        if ($PreviousInstaller -and (
            (Get-FileHash $source).Hash -ne (Get-FileHash examples/hello.html).Hash -or
            (Get-FileHash $css).Hash -ne (Get-FileHash examples/hello.css).Hash
        )) {
            throw 'Upgrade changed the project file'
        }
    }
    if (!$PreviousInstaller) { $source = 'examples/hello.html' }
    presentlib build $source --strict -o "$folder\hello.pptx"
    if ($LASTEXITCODE) { throw 'Build failed' }
    Remove-Item -LiteralPath "$folder\hello.pptx"
    if ($PreviousInstaller) { Remove-Item -LiteralPath $source,$css }
} finally {
    $env:Path = $processPath
    if (Test-Path "$folder\unins000.exe") { RunSetup "$folder\unins000.exe" '' }
    if (Test-Path -LiteralPath $registration) { throw 'Uninstall entry remains' }
    if (Test-Path $folder) { throw 'Installation directory still present' }
    if ($before -cne [Environment]::GetEnvironmentVariable('Path','User')) { throw 'PATH differs after uninstall' }
    'Uninstall restored PATH and removed install directory'
}
