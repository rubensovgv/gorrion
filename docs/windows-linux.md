# Windows y Linux

Una sola base en Rust, en `escritorio/`. Hace lo mismo que la app de Mac, con el mismo diseño y los mismos textos. Los criterios `AC` de [arquitectura.md](arquitectura.md) valen también aquí.

## Partes

| | |
|---|---|
| `nucleo` | Graba, transcribe, corrige y guarda. No sabe de ventanas |
| `app` | La ventana, la isla, la bandeja y lo propio de cada sistema en `plataforma/` |
| `motor` | Puente con whisper.cpp |
| `empaquetado` | Instaladores y licencias |
| `pruebas` | Recorrido de la app ya instalada, con un micrófono virtual |

La interfaz lee un `Estado` y manda `Orden`. Un solo hilo, `modelo`, cambia el estado. Lo que tarda va en otros hilos y vuelve a él por su buzón.

## Por qué así

La prueba inicial tenía que resolver lo difícil: isla transparente sin foco, atajo con pulsar y mantener, pegar en otra app, grabar y transcribir.

- **whisper.cpp con CPU.** Trae Whisper y Parakeet, así que hay un motor y un formato para los dos sistemas. Elige solo las instrucciones que admite cada procesador. Con 10 s de voz en un Mac mini M5, solo con CPU: Parakeet V3 0,25 s, Whisper Base 0,53 s, Whisper Turbo 8,3 s. Por eso Parakeet es el recomendado.
- **egui dibujado con la CPU.** Sin navegador dentro ni tarjeta gráfica. Con la ventana abierta gasta menos de 70 MB sin el modelo. Electron y las ventanas web se descartaron por peso, sin medirlas.
- **La isla es una ventana del sistema**, no de la interfaz: solo así no quita nunca el foco.

## Qué usa en cada sistema

| | Windows | Linux X11 | Linux Wayland |
|---|---|---|---|
| Atajos | `RegisterHotKey` | `XGrabKey` | Portal `GlobalShortcuts` |
| Pegar | `SendInput`, Ctrl+V | XTEST, Mayús+Insertar | Portal `RemoteDesktop`, o teclado virtual en Sway y parecidos |
| Isla | Ventana en capas sin activar | Ventana sin gestor | La misma, por XWayland |
| Micrófono y volumen | WASAPI | PulseAudio o PipeWire | PulseAudio o PipeWire |
| Claves | Administrador de credenciales | Secret Service | Secret Service |
| Arranque | Clave `Run` del usuario | `autostart` | `autostart` |

En Linux se pega con Mayús+Insertar porque también funciona en las terminales.

## Lo que no se puede

- **Windows, apps abiertas como administrador:** no reciben teclas de una app normal. Se copia el texto y se dice.
- **GNOME:** pide permiso para los atajos y para pegar. El icono de la bandeja necesita la extensión AppIndicator. Sin ella, la app se abre desde el menú.
- **KDE Plasma:** avisa con «Sesión de control remoto iniciada» al pegar. Se puede quitar desde el propio aviso.
- **Sway y parecidos:** no hay portal de atajos. La app lo dice en Atajos. Se asigna `gorrion --alternar` a una tecla en la configuración del escritorio.
- **Wayland sin XWayland:** no se ve la isla. El dictado se guarda igual.
- **Mayús+Esc en Wayland:** muchos escritorios no lo aceptan. Allí cancelar es Ctrl+Mayús+Retroceso.

## Diferencias con Mac

- **Probar el micrófono:** te oyes al parar, también con auriculares. En Mac, con auriculares, te oyes en directo.
- **Mantener para hablar:** hace falta una combinación con una tecla. No vale un modificador solo.

## Qué se ha probado

| | Cómo | Resultado |
|---|---|---|
| Windows Server 2025 x64 | Máquina de GitHub Actions, instalador `.exe` | Recorrido completo |
| Ubuntu 22.04 x64, X11 | Máquina de GitHub Actions, `.deb` | Recorrido completo |
| Debian 12 y Fedora, arm64, X11 | Contenedor, `.deb` y `.rpm` | Ventana, modelos, ajustes y desinstalar |
| AppImage, arm64 | Contenedor | Ventana, modelos y ajustes |
| GNOME 51, Wayland | Contenedor | Dictar, pegar, cancelar, claves, volumen, sin red y volver a abrir |
| KDE Plasma 6.3, Wayland | Contenedor | Dictar, pegar, cancelar, bandeja y volver a abrir |
| Sway, Wayland | Contenedor | Dictar y pegar en una terminal |

**No se ha probado** en un ordenador físico: Windows 10 y 11 de escritorio, auriculares Bluetooth, varios monitores o escalas, lector de pantalla, ni apps abiertas como administrador.

El recorrido instala, pasa la bienvenida, baja un modelo, dicta en otra app, cancela, recupera, mata el proceso mientras graba, usa el diccionario, cierra a media frase y desinstala.

## Compilar

Hace falta [Rust](https://rustup.rs), CMake y un compilador de C++ (en Windows, las Build Tools de Visual Studio y Git Bash).

```bash
cd escritorio
bash scripts/motor.sh
export GORRION_MOTOR="$PWD/target/motor"
export LD_LIBRARY_PATH="$GORRION_MOTOR/lib"
cargo test --workspace
cargo build --release -p gorrion --bins
```

En Windows, en vez de `LD_LIBRARY_PATH`, añade `target/motor/lib` al `PATH`.

Los instaladores salen en `target/instaladores` con `bash empaquetado/linux.sh` o `pwsh empaquetado/windows.ps1`. El CI los hace en cada push y los deja como artefactos de la ejecución.
