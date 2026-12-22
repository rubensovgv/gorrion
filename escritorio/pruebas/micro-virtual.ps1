$ErrorActionPreference = 'Stop'
$obra = Join-Path $env:RUNNER_TEMP 'micro'
New-Item -ItemType Directory -Force $obra | Out-Null
foreach ($n in 'devcon.exe', 'setup_sound.ps1', 'vbcable.cer') {
  Invoke-WebRequest "https://raw.githubusercontent.com/LABSN/sound-ci-helpers/8d23f568d34e481a2ce2bc94445795476d29b53a/windows/$n" -OutFile (Join-Path $obra $n)
}
Set-Service AudioSrv -StartupType Automatic
& (Join-Path $obra 'setup_sound.ps1')
Start-Sleep 3
Get-PnpDevice -Class AudioEndpoint -PresentOnly | Format-Table Status, FriendlyName | Out-String | Write-Host
foreach ($r in 'HKLM:', 'HKCU:') {
  foreach ($c in 'microphone', 'microphone/NonPackaged') {
    $k = "$r/SOFTWARE/Microsoft/Windows/CurrentVersion/CapabilityAccessManager/ConsentStore/$c"
    New-Item $k -Force | Out-Null
    Set-ItemProperty $k Value Allow
  }
}
