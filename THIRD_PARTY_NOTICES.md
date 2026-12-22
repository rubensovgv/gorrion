# Third-party notices

Gorrión is built on this work. Each piece keeps its own license.

| Project | What it does here | License |
|---|---|---|
| [whisper.cpp and ggml](https://github.com/ggml-org/whisper.cpp) | Runs Whisper on the Mac's GPU. Runs Whisper and Parakeet on Windows and Linux | MIT |
| [FluidAudio](https://github.com/FluidInference/FluidAudio) | Runs Parakeet on the Neural Engine | Apache 2.0 |
| [Silero VAD](https://github.com/snakers4/silero-vad) | Detects when there is a voice | MIT |
| [Geist](https://github.com/vercel/geist-font) | Typefaces | SIL Open Font License 1.1 ([text](Sources/Gorrion/Resources/Fonts/OFL-Geist.txt)) |

The Windows and Linux app (`escritorio`) also uses:

| Project | What it does there | License |
|---|---|---|
| [egui](https://github.com/emilk/egui) | Window and controls | MIT or Apache 2.0 |
| [winit](https://github.com/rust-windowing/winit), [softbuffer](https://github.com/rust-windowing/softbuffer) | Opens the window and puts pixels on it | Apache 2.0; MIT or Apache 2.0 |
| [AccessKit](https://github.com/AccessKit/accesskit) | Screen readers | Apache 2.0 |
| [windows-rs](https://github.com/microsoft/windows-rs), [wasapi](https://github.com/HEnquist/wasapi-rs) | Windows system functions and sound | MIT or Apache 2.0; MIT |
| [x11rb](https://github.com/psychon/x11rb), [wayland-rs](https://github.com/Smithay/wayland-rs), [wl-clipboard-rs](https://github.com/YaLTeR/wl-clipboard-rs), [zbus](https://github.com/z-galaxy/zbus), [ksni](https://github.com/iovxw/ksni), [pulseaudio-rs](https://github.com/colinmarc/pulseaudio-rs) | Linux desktop, portals, tray and sound | MIT, Apache 2.0 or Unlicense |
| [rusqlite](https://github.com/rusqlite/rusqlite) and [SQLite](https://sqlite.org) | History and settings | MIT; public domain |
| [ureq](https://github.com/algesten/ureq), [rustls](https://github.com/rustls/rustls), [ring](https://github.com/briansmith/ring) | Secure connections | MIT or Apache 2.0; Apache 2.0 and ISC |
| [flacenc](https://github.com/yotarok/flacenc-rs) | Compresses audio for the APIs | Apache 2.0 |
| [spellbook](https://github.com/helix-editor/spellbook) | Checks spelling | MPL 2.0 |
| [RLA-ES](https://github.com/sbosio/rla-es) | Spanish word list | MPL 1.1 ([text](escritorio/nucleo/lexico/es_ES.LICENSE.md)) |
| [SCOWL](http://wordlist.aspell.net) | English word list | SCOWL ([text](escritorio/nucleo/lexico/en_US.LICENSE.txt)) |

Those libraries bring others with them. The installers include the full list with every license text (`licencias.txt`), and `escritorio/empaquetado/licencias.py` stops the build if one is not compatible.

The AppImage carries [type2-runtime](https://github.com/AppImage/type2-runtime) (MIT) and the X11 and xkbcommon client libraries (MIT). The Windows installer is made with [Inno Setup](https://jrsoftware.org/isinfo.php) and includes the Microsoft Visual C++ runtime.

The speech models are not part of this repository. The app downloads them from Hugging Face when you ask for them:

| Model | License |
|---|---|
| [Whisper](https://github.com/openai/whisper) by OpenAI | MIT |
| [Parakeet TDT 0.6B V3](https://huggingface.co/nvidia/parakeet-tdt-0.6b-v3) by NVIDIA | CC BY 4.0 |

Product names belong to their owners. Gorrión is not affiliated with any of them.
