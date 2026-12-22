param([Parameter(Mandatory)][string]$Salida)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/teclado.ps1"
New-Item -ItemType Directory -Force $Salida | Out-Null
$Salida = (Resolve-Path $Salida).Path
$raiz = (Resolve-Path "$PSScriptRoot/..").Path
$datos = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid())
$m = New-Item -ItemType Directory -Force "$datos/Models/parakeetV3"
New-Item -ItemType HardLink -Path "$m/ggml-parakeet-tdt-0.6b-v3-q8_0.bin" -Target "$raiz/target/modelos/ggml-parakeet-tdt-0.6b-v3-q8_0.bin" | Out-Null
$nota = "$datos/nota.txt"; Set-Content $nota ''
$voz = New-Object Media.SoundPlayer "$raiz/target/motor/voz.wav"; $voz.Load()
$editor = Start-Process notepad $nota -PassThru
Write-Host "editor delante: $(Al-Frente $editor)"
$app = Start-Process "$raiz/target/release/examples/prueba.exe" @($datos, 45) -PassThru -NoNewWindow -RedirectStandardOutput "$Salida/registro.txt" -RedirectStandardError "$Salida/errores.txt"
Start-Sleep 6
Al-Frente $editor | Out-Null
Baja 0x11; Baja 0x20
Start-Sleep -Milliseconds 300
$voz.Play()
Start-Sleep 5
$foco = Delante; Foto "$Salida/isla.png"
Start-Sleep 7
Sube 0x20; Sube 0x11
Start-Sleep 6
Foto "$Salida/pegado.png"
Toca 0x11, 0x53
Start-Sleep 1
$editado = Get-Content $nota -Raw
Toca 0x11, 0x20; Start-Sleep 2; Toca 0x10, 0x1B; Start-Sleep 1
$app.WaitForExit()
Stop-Process $editor -Force -ErrorAction SilentlyContinue
Get-Content "$Salida/registro.txt", "$Salida/errores.txt"
$mal = 0
function Comprobar($que, $tiene, $espera) { if ("$tiene".Contains($espera)) { Write-Host "bien · $que" } else { Write-Host "MAL · ${que}: «$tiene»"; $script:mal = 1 } }
Comprobar 'el foco sigue en el editor con la isla delante' $foco 'nota'
Comprobar 'pega en el editor' $editado 'ask what you can do for your country'
Comprobar 'cancelar guarda el dictado' (Get-Content "$Salida/registro.txt" -Raw) 'historial Cancelled'
exit $mal
