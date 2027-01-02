<p align="center"><img src="docs/media/portada-es.webp" alt="Gorrión. Dictado gratis para Mac, Windows y Linux. Pía. Yo escribo."></p>

<p align="center">
  <a href="https://gorrion.app">Web</a> ·
  <a href="#instalar">Instalar</a> ·
  <a href="#adónde-va-tu-voz">Privacidad</a> ·
  <a href="#licencia">Licencia</a> ·
  <a href="CONTRIBUTING.md#colabora-con-gorrión">Colaborar</a> ·
  <a href="README.md">English</a>
</p>

# Expresa tus ideas más rápido, sin depender del teclado

Pulsas un atajo, hablas y el texto aparece donde tienes el cursor: un correo, un chat, tu código. Gorrión es una app para Mac, Windows y Linux. Es gratis, no pide cuenta y puede funcionar entera en tu ordenador.

<p align="center"><img src="docs/media/consola-es.webp" width="820" alt="La ventana de Gorrión, con carcasa gris clara y una pantalla LCD negra con la actividad del mes"></p>

## Qué hace

<table>
<tr>
<td width="50%"><img src="docs/media/modelos-es.webp" alt="Pantalla de modelos, con modelos locales y proveedores de API"></td>
<td width="50%"><h3>Tú eliges quién te escucha</h3>Whisper o Parakeet en tu ordenador. O tu propia clave de Groq, OpenAI, ElevenLabs, Gemini, Deepgram o Mistral. Se cambia con un interruptor.</td>
</tr>
<tr>
<td><h3>Nunca tienes que repetirlo</h3>El audio se guarda en disco mientras hablas. Si un modelo falla, Gorrión lo intenta con otro. Si la app se cierra, la grabación te espera en Historial, igual que lo que cancelaste.</td>
<td><img src="docs/media/historial-es.webp" alt="Pantalla de historial, con reproducir, copiar y volver a transcribir"></td>
</tr>
<tr>
<td><img src="docs/media/diccionario-es.webp" alt="Pantalla de diccionario"></td>
<td><h3>Escribe los nombres como tú</h3>Selecciona una palabra en cualquier sitio, pulsa el atajo y desde entonces todos los modelos la escriben bien.</td>
</tr>
<tr>
<td><h3>Ponlo a tu gusto</h3>Seis islas flotantes y siete colores. El gorrión abre el pico cuando hablas.</td>
<td><img src="docs/media/apariencia-es.webp" alt="Pantalla de apariencia, con seis islas flotantes y siete colores"></td>
</tr>
</table>

Además:

- baja o silencia la música mientras dictas y la devuelve suavemente
- quita los «eh», «em» y otras muletillas
- dicta en español, inglés, italiano, portugués, francés y alemán, con menús en español e inglés
- cuenta tus palabras, tu racha y el tiempo que has ahorrado
- nunca te saca de la app en la que estás

## Atajos

| Mac | Windows y Linux | |
|---|---|---|
| <kbd>⌃</kbd> <kbd>Espacio</kbd> | <kbd>Ctrl</kbd> <kbd>Espacio</kbd> | Toca para empezar y parar, o mantén mientras hablas |
| <kbd>⇧</kbd> <kbd>Esc</kbd> | <kbd>Mayús</kbd> <kbd>Esc</kbd> * | Cancelar. La grabación se queda en Historial |
| <kbd>⌃</kbd> <kbd>⌥</kbd> <kbd>V</kbd> | <kbd>Ctrl</kbd> <kbd>Alt</kbd> <kbd>V</kbd> | Pegar otra vez el último dictado |
| <kbd>⇧</kbd> <kbd>⌃</kbd> <kbd>Espacio</kbd> | <kbd>Ctrl</kbd> <kbd>Mayús</kbd> <kbd>Espacio</kbd> | Añadir el texto seleccionado al diccionario |

Se pueden cambiar todos. * En Linux con Wayland, cancelar es <kbd>Ctrl</kbd> <kbd>Mayús</kbd> <kbd>⌫</kbd>.

## Instalar

Descárgala de [Releases](https://github.com/rubensovgv/gorrion/releases/latest) para Mac, Windows y Linux.

### Mac

Necesitas un Mac con Apple Silicon y macOS 15 o posterior. Descarga [`Gorrion-1.0.1-mac-arm64.dmg`](https://github.com/rubensovgv/gorrion/releases/download/v1.0.1/Gorrion-1.0.1-mac-arm64.dmg), ábrelo y arrastra Gorrión a Aplicaciones.

La app no lleva la firma de Apple, así que macOS avisa la primera vez que la abres. Cierra el aviso, ve a **Ajustes del Sistema › Privacidad y seguridad** y pulsa **Abrir igualmente**. Descárgala solo de este repositorio.

Después elige un modelo y acepta dos permisos:

- **Micrófono**, para oírte.
- **Accesibilidad**, para pegar el texto por ti. Sin él, el texto se copia y lo pegas tú.

#### Compilarla tú

Con [Xcode](https://apps.apple.com/app/xcode/id497799835) y CMake (`brew install cmake`):

```bash
git clone https://github.com/rubensovgv/gorrion.git
cd gorrion
scripts/build-app.sh --install
```

Así la app se firma en tu propio Mac, con un certificado que no sale de él.

### Windows

Windows 10 (1903 o posterior) u 11, de 64 bits. Se instala con [`Gorrion-1.0.1-x64.exe`](https://github.com/rubensovgv/gorrion/releases/download/v1.0.1/Gorrion-1.0.1-x64.exe), sin permisos de administrador.

El instalador no está firmado, así que Windows enseña «Windows protegió su PC». Pulsa **Más información** y **Ejecutar de todas formas**. Descárgalo solo de este repositorio.

Si la app en la que escribes está abierta como administrador, Windows no deja pegar en ella. Gorrión copia el texto y te lo dice.

### Linux

De 64 bits, con glibc 2.35 o posterior (Ubuntu 22.04, Debian 12, Fedora 36 y siguientes).

| | |
|---|---|
| [Debian, Ubuntu, Mint](https://github.com/rubensovgv/gorrion/releases/download/v1.0.1/gorrion_1.0.1_amd64.deb) | `sudo apt install ./gorrion_1.0.1_amd64.deb` |
| [Fedora](https://github.com/rubensovgv/gorrion/releases/download/v1.0.1/gorrion-1.0.1-1.x86_64.rpm) | `sudo dnf install ./gorrion-1.0.1-1.x86_64.rpm` |
| Otras | Da permiso de ejecución a [`Gorrion-1.0.1-x86_64.AppImage`](https://github.com/rubensovgv/gorrion/releases/download/v1.0.1/Gorrion-1.0.1-x86_64.AppImage) y ábrela |

Lo que deja hacer cada escritorio:

| | Atajos | Pegar | Isla | Icono en la barra |
|---|---|---|---|---|
| X11 | Sí | Sí | Sí | Sí |
| GNOME (Wayland) | Con permiso, la primera vez | Con permiso, la primera vez | Sí | Con la extensión AppIndicator |
| KDE Plasma (Wayland) | Sí | Con permiso, la primera vez | Sí | Sí |
| Sway y parecidos | Pon `gorrion --alternar` en un atajo tuyo | Sí | Sí | Según la barra |

En GNOME, para pegar hay que activar **Permitir la interacción remota** en el aviso del sistema. En Wayland la isla necesita XWayland, que viene de serie en esos escritorios.

### Desinstalar

Al desinstalar en Windows o Linux se va la app, pero no tus dictados, ajustes y modelos. Para borrarlos, elimina `%LOCALAPPDATA%\Gorrion` o `~/.local/share/gorrion`.

La AppImage se añade sola al menú. Si la borras, borra también `~/.local/share/applications/app.gorrion.Gorrion.desktop` y los iconos `app.gorrion.Gorrion*` de `~/.local/share/icons`.

Para compilarla en Windows o Linux, mira [docs/windows-linux.md](docs/windows-linux.md).

## Adónde va tu voz

| | Audio | Necesita internet |
|---|---|---|
| **Modelo local** | Se queda en tu ordenador | Solo para descargar el modelo |
| **API** | Va al proveedor que elijas, con tu clave | Siempre |

Si fallan todos los modelos locales y has puesto una clave de API, Gorrión usa esa API como último recurso y te avisa. Se puede desactivar en Modelos.

En Mac, el micrófono queda abierto entre dictados para empezar a grabar al instante, y macOS enseña el punto naranja. Ese audio solo pasa por 0,3 s de memoria: no se guarda ni se envía hasta que dictas. Se apaga en **Ajustes › Voz › Micro siempre listo**.

No hay servidor de Gorrión ni analíticas. Las claves de API se guardan en el almacén seguro del sistema: Llavero en Mac, Administrador de credenciales en Windows y Secret Service en Linux.

## Ligero de verdad

Dibujar la isla usa alrededor del 4 % de un núcleo en un M4 Pro, y casi nada cuando no dictas. El modelo local sale de la memoria tras un rato sin usarse, antes en los equipos de 8 GB. En Windows y Linux no hace falta tarjeta gráfica: grabar usa en torno al 2 % de un núcleo y, en reposo, 0 %. Los números, y lo que probamos y descartamos, están en [docs/rendimiento.md](docs/rendimiento.md).

## Licencia

El código está abierto para leerlo, usarlo, cambiarlo y compartirlo. Lo único que no puedes hacer es ganar dinero con el propio programa.

| Puedes | No puedes |
|---|---|
| Usarlo gratis, también en el trabajo | Venderlo, alquilarlo o cobrar por él |
| Modificarlo como quieras | Ofrecerlo como servicio de pago |
| Hacer un fork y compartirlo gratis | Meterlo en un producto por el que se paga |
| Vender lo que escribas con él | Quitar la licencia o el aviso de derechos |

Es la licencia [PolyForm Noncommercial 1.0.0](LICENSE.md) más un permiso para usarlo en el trabajo. Lo que cuenta es el texto completo. Como limita la venta, no es una licencia de código abierto aprobada por la OSI.

## Colabora

Se agradecen arreglos, funciones nuevas y traducciones. Empieza por [CONTRIBUTING.md](CONTRIBUTING.md#colabora-con-gorrión). Si has encontrado un problema de seguridad, mira [SECURITY.md](SECURITY.md).

| | |
|---|---|
| `Sources/GorrionCore` | Graba, transcribe, corrige y pega |
| `Sources/Gorrion` | La ventana, la isla y la barra de menús |
| `escritorio` | La app de Windows y Linux |
| [docs/arquitectura.md](docs/arquitectura.md) | Cómo funciona y qué tiene que cumplir siempre |
| [docs/mapa-funciones.md](docs/mapa-funciones.md) | Dónde vive cada función |
| [docs/apis.md](docs/apis.md) | Comparativa de proveedores |

Gorrión se apoya en [whisper.cpp](https://github.com/ggml-org/whisper.cpp), [FluidAudio](https://github.com/FluidInference/FluidAudio), [Silero VAD](https://github.com/snakers4/silero-vad), [egui](https://github.com/emilk/egui) y [Geist](https://github.com/vercel/geist-font). Ver [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

<p align="center"><img src="docs/media/gorrion.gif" width="440" alt="Un gorrión hecho de puntos, piando"></p>

<p align="center">Pía lo que quieras. Gorrión lo escribe.<br><sub>© 2026 SOV GLOBAL VENTURES SL · España</sub></p>
