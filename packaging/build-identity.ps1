param(
    [Parameter(Mandatory=$true)][string]$CertificateThumbprint,
    [string]$SdkBin = "C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64"
)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$stage = Join-Path $root 'target\identity-stage'
$dist = Join-Path $root 'dist'
$exe = Join-Path $root 'target\release\fidra-island.exe'
$package = Join-Path $dist 'FidraIsland.Identity.msix'
if (!(Test-Path -LiteralPath $exe)) { throw 'Build the release EXE first: cargo build --release' }
if (!(Test-Path -LiteralPath (Join-Path $SdkBin 'makeappx.exe'))) { throw 'Windows SDK makeappx.exe not found' }
$cert = Get-ChildItem Cert:\CurrentUser\My | Where-Object Thumbprint -eq $CertificateThumbprint | Select-Object -First 1
if (!$cert -or !$cert.HasPrivateKey) { throw 'Signing certificate with private key not found in CurrentUser\My' }
if ($cert.Subject -ne 'CN=Fidra Island') { throw 'Certificate subject must match AppxManifest Publisher: CN=Fidra Island' }
& (Join-Path $SdkBin 'mt.exe') -manifest (Join-Path $PSScriptRoot 'identity\fidra-island.manifest') "-outputresource:$exe;#1"
if ($LASTEXITCODE -ne 0) { throw 'Embedding EXE identity manifest failed' }
New-Item -ItemType Directory -Path $stage, $dist -Force | Out-Null
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'identity\AppxManifest.xml') -Destination (Join-Path $stage 'AppxManifest.xml') -Force
$assets = Join-Path $stage 'Assets'
New-Item -ItemType Directory -Path $assets -Force | Out-Null
Add-Type -AssemblyName System.Drawing
foreach ($tile in @(@('StoreLogo.png',50),@('Square150x150Logo.png',150),@('Square44x44Logo.png',44))) {
    $size = [int]$tile[1]
    $bitmap = [Drawing.Bitmap]::new($size,$size)
    $graphics = [Drawing.Graphics]::FromImage($bitmap)
    $graphics.Clear([Drawing.Color]::FromArgb(9,9,11))
    $graphics.FillEllipse([Drawing.Brushes]::DeepSkyBlue, [int]($size * .22), [int]($size * .22), [int]($size * .56), [int]($size * .56))
    $bitmap.Save((Join-Path $assets $tile[0]), [Drawing.Imaging.ImageFormat]::Png)
    $graphics.Dispose(); $bitmap.Dispose()
}
if (Test-Path -LiteralPath $package) { Remove-Item -LiteralPath $package -Force }
& (Join-Path $SdkBin 'makeappx.exe') pack /d $stage /p $package /o /nv
if ($LASTEXITCODE -ne 0) { throw 'makeappx failed' }
& (Join-Path $SdkBin 'signtool.exe') sign /fd SHA256 /sha1 $CertificateThumbprint $package
if ($LASTEXITCODE -ne 0) { throw 'signtool failed' }
Write-Host "Signed identity package: $package"
