$ErrorActionPreference = 'Stop'
if (!$env:WINDOWS_CERT_THUMBPRINT -or !$env:WINDOWS_TIMESTAMP_URL) {
    throw 'Set WINDOWS_CERT_THUMBPRINT and WINDOWS_TIMESTAMP_URL before signing.'
}
function Sign-ReleaseFile($file) {
    signtool sign /sha1 $env:WINDOWS_CERT_THUMBPRINT /fd SHA256 /tr $env:WINDOWS_TIMESTAMP_URL /td SHA256 $file
    if ($LASTEXITCODE -ne 0) { throw "Signing failed for $file" }
    signtool verify /pa /all $file
    if ($LASTEXITCODE -ne 0) { throw "Verification failed for $file" }
}
Sign-ReleaseFile target/release/presentlib.exe
& "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe" packaging/windows/presentlib.iss
if ($LASTEXITCODE -ne 0) { throw 'Installer compilation failed' }
Sign-ReleaseFile target/dist/presentlib-x86_64-pc-windows-gnu-setup.exe
