$ErrorActionPreference = 'Stop'

$packageArgs = @{
  packageName    = $env:ChocolateyPackageName
  fileType       = 'exe'
  url64bit       = 'https://github.com/TargetZero1/fery/releases/download/v0.5.0/Fery_0.5.0_x64-setup.exe'
  checksum64     = 'f18b37a122de355bc2f89b08aab6aa97e49961677dce7fddba3f46c68587237a'
  checksumType64 = 'sha256'
  silentArgs     = '/S'
  validExitCodes = @(0)
}

Install-ChocolateyPackage @packageArgs
