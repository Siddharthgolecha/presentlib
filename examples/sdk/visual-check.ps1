# Run after powerpoint.ps1. Inputs are RGB exports from the same PowerPoint build.
param([Parameter(Mandatory=$true)][string]$InputDirectory)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$directory = Join-Path (Resolve-Path -LiteralPath $InputDirectory).Path "powerpoint"

function Measure-Render([string]$Case) {
    $image = [Drawing.Bitmap]::FromFile((Join-Path $directory "$Case-1.png"))
    try {
        $area = [Drawing.Rectangle]::new(0, 0, $image.Width, $image.Height)
        $bitmap = $image.LockBits($area, [Drawing.Imaging.ImageLockMode]::ReadOnly, [Drawing.Imaging.PixelFormat]::Format32bppArgb)
        try {
            $size = $bitmap.Stride * $bitmap.Height
            $rgba = [byte[]]::new($size)
            [Runtime.InteropServices.Marshal]::Copy($bitmap.Scan0, $rgba, 0, $size)
            $hash = [Security.Cryptography.SHA256]::Create()
            try {
                # PowerPoint exports opaque PNGs here. RGB and opacity must both match.
                return [PSCustomObject]@{
                    width = $bitmap.Width
                    height = $bitmap.Height
                    digest = [BitConverter]::ToString($hash.ComputeHash($rgba))
                }
            } finally {
                $hash.Dispose()
            }
        } finally {
            $image.UnlockBits($bitmap)
        }
    } finally {
        $image.Dispose()
    }
}

foreach ($pair in @(@('hello','equivalent'), @('template','bound'))) {
    $left = Measure-Render $pair[0]
    $right = Measure-Render $pair[1]
    if ($left.width -ne $right.width -or $left.height -ne $right.height -or $left.digest -ne $right.digest) {
        throw "PowerPoint exports differ for $pair"
    }
    Write-Output "$pair $($left.width) x $($left.height) identical decoded pixels"
}
