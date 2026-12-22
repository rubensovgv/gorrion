# APIs de transcripción

Consultado el 22/12/2026. Error, velocidad y precio: [Artificial Analysis](https://artificialanalysis.ai/speech-to-text), medido sobre todo en inglés y con audios de 10 minutos. Un dictado corto en español puede ordenar distinto.

| Motor | Modelo | Error | Velocidad | $ por hora | Plan gratis | Diccionario |
|---|---|---:|---:|---:|---|---|
| `groqTurbo` | `whisper-large-v3-turbo` | 4,48 % | 253× | 0,04 | Sí | `prompt`, 224 tokens |
| `groqLarge` | `whisper-large-v3` | 4,35 % | 220× | 0,11 | Sí | `prompt`, 224 tokens |
| `openAI` | `gpt-transcribe` | 3,25 % | 54× | 0,27 | No | `keywords[]` y `languages[]` |
| `elevenLabs` | `scribe_v3` | 1,87 % | 98× | 0,20 | Sin confirmar | `keyterms`, 1.000, máx. 50 caracteres y 5 palabras; +20 % de precio |
| `gemini` | `gemini-transcribe-1` | 2,14 % | 152× | 0,19 | Sí, Google puede usar el audio para mejorar sus productos | `custom_vocabulary`, 1.000 |
| `deepgram` | `nova-3` | 5,10 % | 610× | 0,26 | Sin confirmar | `keyterm` repetido, 500 tokens |
| `mistral` | `voxtral-mini-transcribe-3-1` (vista previa) | 1,98 % | 96× | 0,21 | Sin confirmar | `context_bias` |

`whisper-1`, `gpt-4o-transcribe` y `gpt-4o-mini-transcribe` no se usan: OpenAI retira sus modelos de transcripción anteriores el 26/02/2027.

## Documentación

- Groq: https://console.groq.com/docs/speech-to-text.md
- OpenAI: https://developers.openai.com/api/docs/guides/speech-to-text.md
- ElevenLabs: https://elevenlabs.io/docs/api-reference/speech-to-text/convert.md
- Gemini: https://ai.google.dev/gemini-api/docs/transcribe.md.txt
- Deepgram: https://developers.deepgram.com/docs/keyterm.md
- Mistral: https://docs.mistral.ai/llms/api/endpoint/audio/transcriptions/llms.txt

Fuera de esta versión: AssemblyAI, Soniox, Azure y Amazon.
