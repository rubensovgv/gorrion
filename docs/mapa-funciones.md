# Mapa de funciones

Dónde vive cada función y cómo comprobarla. Los criterios `AC` están en [arquitectura.md](arquitectura.md). `N` = `Sources/GorrionCore`, `U` = `Sources/Gorrion`. Interfaz y mecánica se hablan solo por `N/Contrato.swift`.

| Función | Código | Cómo comprobarla | Criterio |
|---|---|---|---|
| Grabar a disco y recuperar tomas huérfanas | `N/Grabacion`, `N/Modelo/Live.swift` | Matar la app mientras graba y reabrir: la toma sale en Historial | AC-1 |
| Elegir micrófono | `N/Grabacion/Entrada.swift`, `N/Grabacion/Captura.swift`, `Sources/GorrionSeguro/GorrionEntrada.m` | Con auriculares Bluetooth puestos, elegir cada micro de la lista y volver a «El del sistema»: graba con todos y la prueba suena, sin cerrarse. Con un micro que no sea Bluetooth elegido, los auriculares no salen de música (la salida sigue a 48 kHz) | AC-16 |
| Micro siempre listo | `N/Grabacion/Captura.swift` (`Feed`, `prepare`, `reconfigured`), `N/Grabacion/Entrada.swift` (`Vigia`), `N/Modelo/Live.swift` (`rearm`, `devicesChanged`), `U/Pantallas/Ajustes.swift`, `U/Marca/Sonido.swift` | Con el ajuste activo, como viene de serie, y un micro que no sea Bluetooth: `log show --predicate 'category == "tiempos"'` da menos de 0,1 s entre «tecla» y «grabando», y la toma incluye lo dicho justo al pulsar. El punto naranja de macOS queda encendido. Conectar unos AirPods con «El del sistema» elegido suelta la espera en vez de dejarlos en modo llamada | AC-2 |
| Atajos, tocar o mantener | `N/Atajos`, `U/Pantallas/Atajos.swift` | Toque corto alterna; mantener graba hasta soltar | AC-2 |
| Cancelar (⇧Escape, configurable) | `N/Atajos`, `N/Modelo/Cola.swift` | La toma cancelada queda en Historial con audio | AC-3 |
| Audio largo y texto incompleto | `N/Motores/Audio.swift`, `N/Motores/Transcripcion.swift` | Audio de más de 5 min: no falta ninguna frase, tampoco en los cortes | AC-4 |
| Motores de API | `N/Motores/API`, `docs/apis.md` | Groq con clave real; el resto con respuestas simuladas | AC-1 |
| Motores locales | `N/Motores/Local.swift` | Transcribir el mismo audio con cada modelo instalado | AC-5 |
| Respaldo si la API falla | `N/Modelo/Cola.swift`, `U/Pantallas/Modelos.swift` | Sin red el texto llega igual y se indica | AC-5 |
| Descargar, vincular y borrar modelos | `N/Modelos`, `U/Pantallas/Modelos.swift` | Turbo vinculado al del Mac; cortar y reanudar una descarga | AC-6 |
| Diccionario y corrección | `N/Diccionario`, `U/Pantallas/Diccionario.swift` | Añadir con ⇧⌃Espacio y dictar el término con API y en local | AC-7 |
| Historial, audio y repetir | `N/Historial`, `U/Pantallas/Historial.swift` | Reproducir, copiar, repetir con otro motor; guarda 20 transcritas y 20 canceladas; las que no tienen texto por un fallo no se borran solas | AC-8 |
| Métricas | `N/Metricas`, `U/Pantallas/Actividad.swift` | Repetir una toma no suma palabras; la racha aguanta el cambio de día | AC-9 |
| Pegar y portapapeles | `N/Entrega` | Pega donde esté el cursor al entregar y el portapapeles conserva lo que tenía (texto o imagen). En Gorrión o con entrada segura solo copia | AC-1 |
| Barra de menús | `U/App/MenuBarra.swift` | Copiar y pegar la última | AC-10 |
| Panel de grabación | `U/HUD` | El gorrión pía con la voz; cancelar y aceptar; no roba el foco | AC-11 |
| Música y vídeos al dictar | `N/Grabacion/Fondo.swift`, `N/Grabacion/Salida.swift`, `U/Pantallas/Ajustes.swift` | Con auriculares Bluetooth y música: baja suave, no cruje y vuelve al volumen exacto, también al salir a mitad o cambiar de auriculares | AC-21 |
| Consumo | `U/Marca/Lienzo.swift`, `N/Motores/Voz.swift`, [rendimiento.md](rendimiento.md) | Grabando con la Consola, menos del 5 % de un núcleo en un M4 Pro | AC-12 |
| Probar el micrófono | `N/Grabacion/Prueba.swift`, `N/Grabacion/Entrada.swift`, `U/Pantallas/Ajustes.swift`, `U/Aparato/Aparato.swift` | La onda se mueve en menos de medio segundo con un micro interno. Con auriculares (toma de cascos o Bluetooth con micro) te oyes en directo; con cualquier altavoz, al parar. Empezar un dictado la corta. Medidas con hardware real, una detrás de otra: `GORRION_HARDWARE=entrada,captura,prueba,cambio,largo,app,repetir,aguante swift test --filter Hardware` (`GORRION_HW_MIC` elige el micro por su UID) | AC-15 |
| Apertura y gorrión de la cabecera | `U/Aparato/Vuelo.swift`, `U/Aparato/Aparato.swift` | Aletea y se deshace en 2,4 s, un clic la salta; con Reducir movimiento la cabecera no se mueve | AC-12 |
| Español e inglés | `N/Idioma.swift`, `U/Pantallas/Ajustes.swift` | Cambiar en Ajustes: ventana, panel, menú y avisos cambian sin reiniciar | AC-14 |
| Claves de API | `N/Ajustes/Llavero.swift` | Solo en el Llavero; buscar la clave en repo, ajustes y registros | AC-13 |
| Marca e icono | `scripts/generar-marca.py`, `marca/` | Regenerar no cambia ningún archivo | AC-14 |
| Compilar, firmar e instalar | `scripts/build-app.sh` | `codesign --verify --deep --strict` | |
| Instalador de Mac | `scripts/empaquetar-mac.sh` | Deja el `.dmg` junto a la app compilada y falla si el binario lleva rutas del equipo. Se genera siempre en el Mac que guarda la firma local, para que quien actualiza conserve los permisos | |

Capturas de todas las pantallas con datos de muestra: `Gorrion --capturas <carpeta> [--ingles] [--vuelo]`.

## Windows y Linux

`E` = `escritorio`. `E/nucleo` es la mecánica, `E/app` la interfaz y `E/motor` el puente con whisper.cpp. Fuentes, gorriones y casi todos los sonidos se leen de `Sources/Gorrion/Resources`; los tres de la sintonía, de `E/app/sonidos`. Las decisiones y lo que cambia en cada sistema, en [windows-linux.md](windows-linux.md).

| Función | Código | Cómo comprobarla |
|---|---|---|
| Grabar a disco y recuperar | `E/nucleo/src/captura.rs`, `modelo.rs` | `recorrido.py --parte dictado`: mata el proceso mientras graba |
| Motores locales y de API | `E/nucleo/src/local.rs`, `api.rs`, `transcripcion.rs` | `cargo test -p gorrion-nucleo` |
| Descargar modelos | `E/nucleo/src/catalogo.rs`, `red.rs` | `recorrido.py --parte ventana --bajar` |
| Diccionario, historial y métricas | `E/nucleo/src/palabras.rs`, `almacen.rs`, `totales.rs` | `cargo test -p gorrion-nucleo` |
| Bajar y devolver el volumen | `E/nucleo/src/fondo.rs`, `E/app/src/plataforma/*/audio.rs` | `cargo test -p gorrion-nucleo --test fondo` |
| Atajos y pegar en Windows | `E/app/src/plataforma/windows/teclado.rs`, `entrega.rs` | `recorrido.py` en Windows |
| Atajos y pegar en Linux | `E/app/src/plataforma/linux/equis.rs`, `portal.rs`, `virtual_.rs` | `recorrido.py` en X11; a mano en GNOME, KDE y Sway |
| Isla | `E/app/src/interfaz/isla.rs`, `isla_viva.rs`, `plataforma/*/isla.rs` | El recorrido mira que el foco no se mueva |
| Ventana y pantallas | `E/app/src/app.rs`, `interfaz/` | `gorrion --capturas <carpeta> [--ingles]` |
| Bandeja | `E/app/src/bandeja` | El menú trae lo mismo que en Mac |
| Claves y arranque con el sistema | `E/app/src/plataforma/*/sesion.rs` | `secret-tool search xdg:schema app.gorrion.Gorrion` o el Administrador de credenciales |
| Una sola copia abierta | `E/app/src/unica.rs` | `gorrion --alternar`, `gorrion --salir` |
| Instaladores y licencias | `E/empaquetado` | El CI instala, recorre y desinstala |
