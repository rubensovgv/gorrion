# Rendimiento

Medido el 22/12/2026 en un MacBook Pro M4 Pro con macOS 27. El porcentaje de CPU es sobre un solo núcleo. En un Mac más modesto los números suben, pero la proporción se mantiene.

## Antes y después

| | Antes | Después |
|---|---:|---:|
| Grabando, isla Consola | 10,3 % | 3,6 % |
| Grabando, isla Consola con la ventana abierta | 15,7 % | 4,6 % |
| Grabando, isla Larga | 7,1 % | 2,5 % |
| Grabando, isla Onda | 7,0 % | 2,5 % |
| Grabando, isla Círculo | 6,3 % | 3,0 % |
| Grabando, isla Gorrión | 4,1 % | 0,5 % |
| Grabando, isla Mínima | 0,6 % | 0,3 % |
| Motor local cargado, sin hacer nada | 0,45 % | 0,01 % |
| Ejecutable | 19,1 MB | 13,5 MB |

La transcripción tarda y acierta lo mismo que antes.

## Qué gastaba

- **Las animaciones.** SwiftUI rehacía la vista entera en cada fotograma. Ahora las ondas se pintan en `Marca/Lienzo.swift`, una vista de AppKit que dibuja solo lo suyo y se para cuando no se ve.
- **El motor local en reposo.** ggml despertaba un hilo unas 200 veces por segundo para retener la memoria de la gráfica. Se apaga con `GGML_METAL_NO_RESIDENCY`. La velocidad no cambia.
- **La memoria del modelo.** Whisper Turbo ocupa unos 600 MB. Se suelta tras 20 minutos sin dictar, o tras 5 en un Mac de 8 GB. Cargarlo de nuevo cuesta 0,2 s, y hasta 4 s si macOS ya lo había sacado de la memoria.
- **Símbolos e iconos repetidos** dentro de la app.

## Qué se probó y se descartó

- **Acortar la ventana de audio de Whisper** (`audio_ctx`). Es un 40 % más rápido, pero cambió 27 de 479 palabras en dictados reales. No compensa.
- **Más o menos hilos de CPU.** Sin diferencia: el trabajo lo hace la gráfica.
- **Quitar la detección de voz.** Tarda entre 4 y 190 ms y evita que el modelo invente texto en los silencios.

## Con pocos recursos

- Parakeet V3 es el más rápido y usa el Neural Engine.
- Whisper Small y Base ocupan mucho menos que Turbo, a cambio de más errores.
- Con una API el Mac casi no trabaja, pero el audio sale de él.
- La isla Mínima y la isla Gorrión son las que menos gastan.
