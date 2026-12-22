# Third-party notices

Gorrión is built on this work. Each piece keeps its own license.

| Project | What it does here | License |
|---|---|---|
| [whisper.cpp and ggml](https://github.com/ggml-org/whisper.cpp) | Runs Whisper on the Mac's GPU | MIT |
| [FluidAudio](https://github.com/FluidInference/FluidAudio) | Runs Parakeet on the Neural Engine | Apache 2.0 |
| [Silero VAD](https://github.com/snakers4/silero-vad) | Detects when there is a voice | MIT |
| [Geist](https://github.com/vercel/geist-font) | Typefaces | SIL Open Font License 1.1 ([text](Sources/Gorrion/Resources/Fonts/OFL-Geist.txt)) |

The speech models are not part of this repository. The app downloads them from Hugging Face when you ask for them:

| Model | License |
|---|---|
| [Whisper](https://github.com/openai/whisper) by OpenAI | MIT |
| [Parakeet TDT 0.6B V3](https://huggingface.co/nvidia/parakeet-tdt-0.6b-v3) by NVIDIA | CC BY 4.0 |

Product names belong to their owners. Gorrión is not affiliated with any of them.
