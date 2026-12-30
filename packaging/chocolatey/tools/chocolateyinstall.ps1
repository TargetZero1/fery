$ErrorActionPreference = 'Stop'

$packageArgs = @{
  packageName    = $env:ChocolateyPackageName
  fileType       = 'exe'
  url64bit       = 'https://github.com/TargetZero1/fery/releases/download/v0.8.0/Fery_0.8.0_x64-setup.exe'
  checksum64     = '826e630e623f3f7f8d87b3fa66a3bfa87b470333864371d1d6c7a64598a4de7d'
  checksumType64 = 'sha256'
  silentArgs     = '/S'
  validExitCodes = @(0)
}

Install-ChocolateyPackage @packageArgs
