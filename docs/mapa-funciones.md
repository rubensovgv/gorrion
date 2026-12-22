# Mapa de funciones

Dónde vive cada función y cómo comprobarla. Los criterios `AC` están en [arquitectura.md](arquitectura.md). `N` = `Sources/GorrionCore`, `U` = `Sources/Gorrion`. Interfaz y mecánica se hablan solo por `N/Contrato.swift`.

| Función | Código | Cómo comprobarla | Criterio |
|---|---|---|---|
| Grabar a disco y recuperar tomas huérfanas | `N/Grabacion`, `N/Modelo/Live.swift` | Matar la app mientras graba y reabrir: la toma sale en Historial | AC-1 |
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
| Pegar y portapapeles | `N/Entrega` | Pega donde esté el cursor al entregar. En Gorrión o con entrada segura solo copia | AC-1 |
| Barra de menús | `U/App/MenuBarra.swift` | Copiar y pegar la última | AC-10 |
| Panel de grabación | `U/HUD` | El gorrión pía con la voz; cancelar y aceptar; no roba el foco | AC-11 |
| Música y vídeos al dictar | `N/Grabacion/Fondo.swift`, `N/Grabacion/Salida.swift`, `U/Pantallas/Ajustes.swift` | Con auriculares Bluetooth y música: baja suave, no cruje y vuelve al volumen exacto, también al salir a mitad o cambiar de auriculares | AC-21 |
| Consumo | `U/Marca/Lienzo.swift`, `N/Motores/Voz.swift`, [rendimiento.md](rendimiento.md) | Grabando con la Consola, menos del 5 % de un núcleo en un M4 Pro | AC-12 |
| Probar el micrófono | `N/Grabacion/Prueba.swift`, `U/Pantallas/Ajustes.swift`, `U/Aparato/Aparato.swift` | Con auriculares te oyes en directo; con altavoces, al parar. Empezar un dictado la corta | AC-15 |
| Apertura y gorrión de la cabecera | `U/Aparato/Vuelo.swift`, `U/Aparato/Aparato.swift` | Aletea y se deshace en 2,4 s, un clic la salta; con Reducir movimiento la cabecera no se mueve | AC-12 |
| Español e inglés | `N/Idioma.swift`, `U/Pantallas/Ajustes.swift` | Cambiar en Ajustes: ventana, panel, menú y avisos cambian sin reiniciar | AC-14 |
| Claves de API | `N/Ajustes/Llavero.swift` | Solo en el Llavero; buscar la clave en repo, ajustes y registros | AC-13 |
| Marca e icono | `scripts/generar-marca.py`, `marca/` | Regenerar no cambia ningún archivo | AC-14 |
| Compilar, firmar e instalar | `scripts/build-app.sh` | `codesign --verify --deep --strict` | |

Capturas de todas las pantallas con datos de muestra: `Gorrion --capturas <carpeta> [--ingles] [--vuelo]`.
