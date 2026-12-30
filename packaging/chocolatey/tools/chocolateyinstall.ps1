$ErrorActionPreference = 'Stop'

$packageArgs = @{
  packageName    = $env:ChocolateyPackageName
  fileType       = 'exe'
  url64bit       = 'https://github.com/TargetZero1/fery/releases/download/v0.7.0/Fery_0.7.0_x64-setup.exe'
  checksum64     = 'b547e72286af1bfd471f42bd57323e9a4058a9bb594e97783f06da5b97062dd3'
  checksumType64 = 'sha256'
  silentArgs     = '/S'
  validExitCodes = @(0)
}

Install-ChocolateyPackage @packageArgs
