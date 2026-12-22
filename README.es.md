<p align="center"><img src="docs/media/portada-es.webp" alt="Gorrión. Dictado gratis para Mac. Pía. Yo escribo."></p>

<p align="center">
  <a href="https://gorrion.app">Web</a> ·
  <a href="#instalar">Instalar</a> ·
  <a href="#adónde-va-tu-voz">Privacidad</a> ·
  <a href="#licencia">Licencia</a> ·
  <a href="CONTRIBUTING.md#colabora-con-gorrión">Colaborar</a> ·
  <a href="README.md">English</a>
</p>

# Expresa tus ideas más rápido, sin depender del teclado

Pulsas un atajo, hablas y el texto aparece donde tienes el cursor: un correo, un chat, tu código. Gorrión es una app nativa para Mac. Es gratis, no pide cuenta y puede funcionar entera en tu ordenador.

<p align="center"><img src="docs/media/consola-es.webp" width="820" alt="La ventana de Gorrión, con carcasa gris clara y una pantalla LCD negra con la actividad del mes"></p>

## Qué hace

<table>
<tr>
<td width="50%"><img src="docs/media/modelos-es.webp" alt="Pantalla de modelos, con modelos locales y proveedores de API"></td>
<td width="50%"><h3>Tú eliges quién te escucha</h3>Whisper o Parakeet en tu Mac. O tu propia clave de Groq, OpenAI, ElevenLabs, Gemini, Deepgram o Mistral. Se cambia con un interruptor.</td>
</tr>
<tr>
<td><h3>Nunca tienes que repetirlo</h3>El audio se guarda en disco mientras hablas. Si un modelo falla, Gorrión lo intenta con otro. Si la app se cierra, la grabación te espera en Historial, igual que lo que cancelaste.</td>
<td><img src="docs/media/historial-es.webp" alt="Pantalla de historial, con reproducir, copiar y volver a transcribir"></td>
</tr>
<tr>
<td><img src="docs/media/diccionario-es.webp" alt="Pantalla de diccionario"></td>
<td><h3>Escribe los nombres como tú</h3>Selecciona una palabra en cualquier sitio, pulsa <kbd>⇧</kbd> <kbd>⌃</kbd> <kbd>Espacio</kbd> y desde entonces todos los modelos la escriben bien.</td>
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

| Teclas | |
|---|---|
| <kbd>⌃</kbd> <kbd>Espacio</kbd> | Toca para empezar y parar, o mantén mientras hablas |
| <kbd>⇧</kbd> <kbd>Esc</kbd> | Cancelar. La grabación se queda en Historial |
| <kbd>⌃</kbd> <kbd>⌥</kbd> <kbd>V</kbd> | Pegar otra vez el último dictado |
| <kbd>⇧</kbd> <kbd>⌃</kbd> <kbd>Espacio</kbd> | Añadir el texto seleccionado al diccionario |

Se pueden cambiar todos.

## Instalar

Todavía no hay una descarga lista. Llegará cuando Apple haya firmado la app. Mientras, puedes compilarla en unos minutos.

Necesitas un Mac con Apple Silicon, macOS 15 o posterior, [Xcode](https://apps.apple.com/app/xcode/id497799835) y CMake (`brew install cmake`).

```bash
git clone https://github.com/rubensovgv/gorrion.git
cd gorrion
scripts/build-app.sh --install
```

Después abre Gorrión desde Aplicaciones, elige un modelo y acepta dos permisos:

- **Micrófono**, para oírte.
- **Accesibilidad**, para pegar el texto por ti. Sin él, el texto se copia y lo pegas tú.

La app se firma en tu propio Mac, con un certificado que no sale de él.

## Adónde va tu voz

| | Audio | Necesita internet |
|---|---|---|
| **Modelo local** | Se queda en tu Mac | Solo para descargar el modelo |
| **API** | Va al proveedor que elijas, con tu clave | Siempre |

Si fallan todos los modelos locales y has puesto una clave de API, Gorrión usa esa API como último recurso y te avisa. Se puede desactivar en Modelos.

No hay servidor de Gorrión ni analíticas. Las claves de API se guardan en el Llavero de macOS.

## Ligero para tu Mac

Dibujar la isla usa alrededor del 4 % de un núcleo en un M4 Pro, y casi nada cuando no dictas. El modelo local sale de la memoria tras un rato sin usarse, antes en los Mac de 8 GB. Los números, y lo que probamos y descartamos, están en [docs/rendimiento.md](docs/rendimiento.md).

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
| [docs/arquitectura.md](docs/arquitectura.md) | Cómo funciona y qué tiene que cumplir siempre |
| [docs/mapa-funciones.md](docs/mapa-funciones.md) | Dónde vive cada función |
| [docs/apis.md](docs/apis.md) | Comparativa de proveedores |

Gorrión se apoya en [whisper.cpp](https://github.com/ggml-org/whisper.cpp), [FluidAudio](https://github.com/FluidInference/FluidAudio), [Silero VAD](https://github.com/snakers4/silero-vad) y [Geist](https://github.com/vercel/geist-font). Ver [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

<p align="center"><img src="docs/media/gorrion.gif" width="440" alt="Un gorrión hecho de puntos, piando"></p>

<p align="center">Pía lo que quieras. Gorrión lo escribe.<br><sub>© 2026 SOV GLOBAL VENTURES SL · España</sub></p>
