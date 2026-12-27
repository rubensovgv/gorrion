# Cómo funciona Gorrión

App de dictado para macOS, nativa y ligera. Pulsas un atajo, hablas y el texto aparece donde tienes el cursor.
Swift 6 + SwiftUI/AppKit, sin Electron ni webview. Bundle `com.sovgv.gorrion`, nombre visible «Gorrión», macOS 15+, solo Apple Silicon.

## Principio que manda sobre todo

**Nunca se pierde lo que alguien ha dictado.** El audio se escribe en disco mientras se graba y se conserva hasta que hay texto. Todo fallo (red, 429, motor, cierre de la app, Escape accidental) deja una entrada en el historial desde la que se puede volver a transcribir. Ninguna fase puede quedarse colgada: todas tienen límite de tiempo.

## Partes

- `Sources/GorrionCore`: grabar, transcribir, corregir y entregar.
- `Sources/Gorrion`: ventana, isla, barra de menús y marca.
- `Sources/GorrionCore/Contrato.swift` une las dos. La interfaz solo usa lo que está ahí.

## Mecánica

1. **Grabación.** El micro se lee directo del dispositivo con un IOProc de CoreAudio (`Entrada.swift`, con el ciclo de E/S en C dentro de `Sources/GorrionSeguro`), a 16 kHz mono y con escritura incremental a disco. No se usa AVAudioEngine para grabar: une el micro a la salida del sistema y sigue al micro por defecto, lo que dejaba los auriculares Bluetooth en modo llamada y bloqueaba el arranque varios segundos. El ciclo de E/S solo copia a un anillo; la conversión y el disco van en otra cola, y al parar se entrega también lo que quedaba en el anillo. Abrir un micro interno cuesta unas decenas de milisegundos. Con «Micro siempre listo», que viene activado y se apaga en Ajustes, el micro queda abierto entre dictados y el audio solo pasa por un anillo de 0,3 s en memoria que se vuelca al empezar la toma; no se usa con micros Bluetooth, que dejarían los auriculares en modo llamada, ni con el micro del iPhone. Cambio de micro a mitad: se sigue grabando en la misma toma, y un aviso del sistema solo rehace la conexión si el micro murió o cambió de formato. Si el micro elegido no está conectado se usa el del sistema. Si en 2 s no llega señal, aviso. El arranque tiene 12 s de límite. Al arrancar la app, las tomas huérfanas se recuperan al historial.
2. **Atajos.** Carbon `RegisterEventHotKey` con pulsación y liberación. Dos acciones, «Activar y parar» y «Mantener para hablar». Si comparten combinación (por defecto las dos son ⌃Espacio), toque corto alterna y mantener más de 350 ms graba hasta soltar. ⇧⌃Espacio añade la selección al diccionario. ⌃⌥V pega la última. ⇧Escape cancela, se puede cambiar y solo se registra mientras se graba o se transcribe. También se admiten modificadores sueltos (Fn, ⌘ derecho, ⌥ derecho) para mantener.
3. **Motores.** Groq (`whisper-large-v3-turbo` y `whisper-large-v3`), Whisper local (whisper.cpp con Metal) y Parakeet V3 (FluidAudio, Neural Engine). Si Groq falla, da 429 o tarda demasiado, se usa el motor local instalado y se indica.
4. **Audio largo.** A Groq se envía FLAC. Por encima de 8 min o 20 MB se corta en silencios y se une en orden. Local: se transcribe por segmentos. Control de texto incompleto: si las palabras son muy pocas para los segundos con voz, se reintenta una vez sin prompt o con otro motor y, si sigue igual, se marca para revisar.
5. **Alucinaciones.** Un audio sin voz no se envía. Se filtran las frases típicas de Whisper en silencio («Subtítulos realizados por la comunidad de Amara.org», «Gracias por ver el vídeo») solo cuando son todo el resultado o la cola tras el final de la voz.
6. **Diccionario.** Funciona con todos los motores en dos pasos: pista previa (`prompt` en Groq y Whisper, máximo 224 tokens, primero los términos más usados) y corrección posterior local por similitud y sustituciones exactas. La corrección no puede tocar palabras corrientes en español.
7. **Entrega.** Se copia al portapapeles y se pega con ⌘V sintético. Tras pegar, el portapapeles vuelve a tener lo que había antes de dictar; la última transcripción se pega otra vez con su atajo (⌃⌘V). Si no se pudo pegar, el texto se queda en el portapapeles. Con entrada segura activa solo se copia.
8. **Historial.** Últimas 20 tomas con audio (configurable), reproducir, copiar, volver a transcribir con cualquier motor. Una toma cancelada también queda.
9. **Métricas.** Agregado diario propio que no depende del historial: palabras, segundos hablados, dictados. Volver a transcribir no suma.
10. **Modelos.** Catálogo con descarga reanudable, SHA-256 y borrado. Detecta modelos ya presentes en el Mac y los vincula con un clon APFS, que no ocupa espacio y no se rompe si se borra el original.
11. **Claves de API.** En el Llavero. Nunca en el repo, en ajustes ni en registros.

## Además

Grabar sin perder nada tras un cierre inesperado · recuperar lo cancelado con Escape · motor de reserva automático · importar el diccionario de Handy · detectar conflicto de ⌃Espacio con macOS u otra app · bajar o silenciar la música al dictar · quitar muletillas · sonidos discretos · abrir al iniciar sesión · tiempo ahorrado frente a teclear.

## Diseño

La ventana es un aparato: carcasa gris clara, a la izquierda el panel con los selectores físicos, a la derecha una pantalla LCD negra incrustada donde ocurre todo. Geist para texto y Geist Pixel para cifras y estado. Naranja solo para grabar, selección y acción principal. El HUD es un rectángulo con esquinas redondeadas con pantalla LCD: onda, gorrión que pía con la voz, cancelar y aceptar.

## Criterios

- [AC-1] Con ⌃Espacio se graba, se transcribe con Groq y el texto aparece en el campo enfocado al entregar, aunque se haya cambiado de app. Si Gorrión está delante, solo se copia.
- [AC-2] Toque corto alterna y mantener graba hasta soltar.
- [AC-3] El atajo de cancelar (⇧Escape de serie, configurable) cancela y la toma se puede recuperar.
- [AC-4] Un dictado de más de 5 minutos sale completo.
- [AC-5] Sin red, el dictado se transcribe en local.
- [AC-6] Los modelos se descargan desde la app y Whisper Turbo queda vinculado al que ya hay en el Mac.
- [AC-7] ⇧⌃Espacio añade la selección al diccionario y la siguiente transcripción la respeta, también con Groq.
- [AC-8] El historial guarda las últimas 20 con audio y permite reproducir, copiar y volver a transcribir.
- [AC-9] Las métricas muestran calendario tipo GitHub, racha y palabras del mes y totales.
- [AC-10] La barra de menús permite copiar y pegar la última transcripción.
- [AC-11] El gorrión pía con la voz en el HUD.
- [AC-12] En reposo, 0 % de CPU sostenida.
- [AC-13] La clave no aparece en el repo ni en registros.
- [AC-14] Sin IA slop (FE-18).
- [AC-15] En Ajustes se puede probar el micro: onda en directo, te oyes y el gorrión de la cabecera pía con la voz. No deja rastro en historial ni métricas.
- [AC-16] Un dictado de 15 minutos no se pierde: la grabación sigue aunque cambie o se desconecte el micro, y el audio queda entero en disco aunque la app se cierre de golpe.
- [AC-17] Si la transcripción falla, se repite sola desde el audio guardado con otro modelo, el panel lo dice y el texto se entrega igual.
- [AC-18] Los audios muy cortos, de medio segundo a segundo y medio, se transcriben sin perder el principio ni el final. Con silencio no se inventa texto.
- [AC-19] La primera vez que se abre una instalación nueva sale la bienvenida: encendido con sonido, pregunta el nombre y da paso a la consola. No sale al volver a abrir ni al actualizar.
- [AC-20] En Apariencia se elige entre seis islas y siete colores. El color sustituye al naranja en toda la app menos en los avisos. Con cualquier isla se puede cancelar y terminar al pasar el ratón, y todo aviso que pide leer algo sale con texto.
- [AC-21] Al dictar, la música y los vídeos siguen igual, bajan o se silencian, según Ajustes. El volumen baja y vuelve suave, sin crujidos al cambiar de modo los auriculares, y siempre acaba donde estaba, aunque la app se cierre, los auriculares se desconecten o cambie la salida.

## Más adelante

Cuando haya cuenta de Apple y descarga pública: botón "Actualizar" a la derecha del nombre, visible solo con versión nueva, y "Actualizaciones automáticas" en Ajustes. Nunca durante un dictado.
