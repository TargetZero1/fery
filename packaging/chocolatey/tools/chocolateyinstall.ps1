$ErrorActionPreference = 'Stop'

$packageArgs = @{
  packageName    = $env:ChocolateyPackageName
  fileType       = 'exe'
  url64bit       = 'https://github.com/TargetZero1/fery/releases/download/v0.6.0/Fery_0.6.0_x64-setup.exe'
  checksum64     = '5290728ce59d5e7089298b7d2871ec89b91b0024c738c5840938440b1b4ef957'
  checksumType64 = 'sha256'
  silentArgs     = '/S'
  validExitCodes = @(0)
}

Install-ChocolateyPackage @packageArgs
