$ErrorActionPreference = 'Stop'

$packageArgs = @{
  packageName    = $env:ChocolateyPackageName
  fileType       = 'exe'
  url64bit       = 'https://github.com/TargetZero1/fery/releases/download/v0.3.0/Fery_0.3.0_x64-setup.exe'
  checksum64     = '72b01a6c523dd01745aeab0f6b82ae731dd873dee626157c61ba6053a595a11e'
  checksumType64 = 'sha256'
  silentArgs     = '/S'
  validExitCodes = @(0)
}

Install-ChocolateyPackage @packageArgs
