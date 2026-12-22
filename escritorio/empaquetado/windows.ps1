$ErrorActionPreference = 'Stop'
Set-Location "$PSScriptRoot/.."
$motor = if ($env:GORRION_MOTOR) { $env:GORRION_MOTOR } else { 'target/motor' }
$p = 'target/paquete'
if (Test-Path $p) { Remove-Item $p -Recurse -Force }
New-Item -ItemType Directory $p | Out-Null
Copy-Item target/release/gorrion.exe $p
Copy-Item "$motor/lib/*.dll" $p
Copy-Item "$motor/silero.bin", ../LICENSE.md, ../THIRD_PARTY_NOTICES.md $p
python empaquetado/licencias.py "$p/licencias.txt"
if ($LASTEXITCODE) { throw 'licencias' }
$vs = & "${env:ProgramFiles(x86)}/Microsoft Visual Studio/Installer/vswhere.exe" -latest -products * -property installationPath
$crt = Get-ChildItem "$vs/VC/Redist/MSVC/*/x64/Microsoft.VC14*.CRT" -Directory | Sort-Object FullName | Select-Object -Last 1
Copy-Item "$crt/vcruntime140*.dll", "$crt/msvcp140*.dll" $p
$iscc = @("${env:ProgramFiles(x86)}/Inno Setup 6/ISCC.exe", "$env:ProgramFiles/Inno Setup 6/ISCC.exe") | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $iscc) {
  choco install innosetup --version 6.4.3 -y --no-progress | Out-Null
  $iscc = "${env:ProgramFiles(x86)}/Inno Setup 6/ISCC.exe"
}
$version = (Select-String -Path Cargo.toml, app/Cargo.toml -Pattern '^version = "(.+)"' | Select-Object -First 1).Matches[0].Groups[1].Value
& $iscc /Qp "/DVersion=$version" empaquetado/windows.iss
if ($LASTEXITCODE) { throw 'instalador' }
Get-ChildItem $p, target/instaladores | Format-Table Name, Length
