$ErrorActionPreference = 'Stop'

$packageArgs = @{
  packageName    = $env:ChocolateyPackageName
  fileType       = 'exe'
  url64bit       = 'https://github.com/TargetZero1/fery/releases/download/v0.3.0/Fery_0.3.0_x64-setup.exe'
  checksum64     = '3c1c5b91c2e0977ca817df68d38a09242986c69126ec7653c52768c2fd7ce169'
  checksumType64 = 'sha256'
  silentArgs     = '/S'
  validExitCodes = @(0)
}

Install-ChocolateyPackage @packageArgs
