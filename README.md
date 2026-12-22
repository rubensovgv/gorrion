<p align="center"><img src="docs/media/portada-en.webp" alt="Gorrión. Free dictation for Mac. You chirp. I type."></p>

<p align="center">
  <a href="https://gorrion.app">Website</a> ·
  <a href="#install">Install</a> ·
  <a href="#where-your-voice-goes">Privacy</a> ·
  <a href="#license">License</a> ·
  <a href="CONTRIBUTING.md">Contribute</a> ·
  <a href="README.es.md">Español</a>
</p>

# Get your ideas out faster, without the keyboard in the way

Press a shortcut, talk, and the text appears wherever your cursor is: an email, a chat, your code. Gorrión is a native Mac app. It is free, needs no account, and can run entirely on your computer.

<p align="center"><img src="docs/media/consola-en.webp" width="820" alt="The Gorrión window, with its light grey casing and a black LCD showing this month's activity"></p>

## What it does

<table>
<tr>
<td width="50%"><img src="docs/media/modelos-en.webp" alt="Models screen, with local models and API providers"></td>
<td width="50%"><h3>You pick who listens</h3>Whisper or Parakeet on your Mac. Or your own key for Groq, OpenAI, ElevenLabs, Gemini, Deepgram or Mistral. One switch changes between them.</td>
</tr>
<tr>
<td><h3>You never have to say it twice</h3>Audio is saved to disk while you speak. If a model fails, Gorrión retries with another one. If the app closes, the recording is waiting in History, and so is anything you cancelled.</td>
<td><img src="docs/media/historial-en.webp" alt="History screen, with playback, copy and transcribe again"></td>
</tr>
<tr>
<td><img src="docs/media/diccionario-en.webp" alt="Dictionary screen"></td>
<td><h3>It spells names your way</h3>Select a word anywhere, press <kbd>⇧</kbd> <kbd>⌃</kbd> <kbd>Space</kbd>, and every model gets it right from then on.</td>
</tr>
<tr>
<td><h3>It looks like yours</h3>Six floating islands and seven colors. The sparrow opens its beak when you talk.</td>
<td><img src="docs/media/apariencia-en.webp" alt="Appearance screen, with six floating islands and seven colors"></td>
</tr>
</table>

It also:

- lowers or mutes your music while you dictate, and brings it back smoothly
- strips "um", "uh" and other filler words
- dictates in English, Spanish, Italian, Portuguese, French and German, with menus in English and Spanish
- counts your words, your streak and the time you've saved
- never takes focus away from the app you're in

## Shortcuts

| Keys | |
|---|---|
| <kbd>⌃</kbd> <kbd>Space</kbd> | Tap to start and stop, or hold while you talk |
| <kbd>⇧</kbd> <kbd>Esc</kbd> | Cancel. The recording stays in History |
| <kbd>⌃</kbd> <kbd>⌥</kbd> <kbd>V</kbd> | Paste the last dictation again |
| <kbd>⇧</kbd> <kbd>⌃</kbd> <kbd>Space</kbd> | Add the selected text to the dictionary |

You can change all of them.

## Install

There is no ready-made download yet. It will arrive once Apple has signed the app. Until then you can build it in a few minutes.

You need a Mac with Apple silicon, macOS 15 or later, [Xcode](https://apps.apple.com/app/xcode/id497799835) and CMake (`brew install cmake`).

```bash
git clone https://github.com/rubensovgv/gorrion.git
cd gorrion
scripts/build-app.sh --install
```

Then open Gorrión from Applications, pick a model and allow two permissions:

- **Microphone**, to hear you.
- **Accessibility**, to paste the text for you. Without it, the text is copied and you paste it yourself.

The app is signed on your own Mac, with a certificate that never leaves it.

## Where your voice goes

| | Audio | Needs internet |
|---|---|---|
| **Local model** | Stays on your Mac | Only to download the model |
| **API** | Goes to the provider you chose, with your key | Always |

If every local model fails and you have added an API key, Gorrión uses that API as a last resort and tells you. You can turn this off in Models.

There is no Gorrión server and no analytics. API keys are kept in the macOS Keychain.

## Light on your Mac

Drawing the island takes about 4% of one CPU core on an M4 Pro, and close to nothing when you're not dictating. The local model leaves memory after a while without use, sooner on 8 GB Macs. The numbers, and what we tried and dropped, are in [docs/rendimiento.md](docs/rendimiento.md) (Spanish).

## License

The code is open to read, use, change and share. The one thing you can't do is make money from the software itself.

| You can | You can't |
|---|---|
| Use it for free, at work too | Sell it, rent it or charge for it |
| Change it however you like | Offer it as a paid service |
| Fork it and share it for free | Put it inside a product people pay for |
| Sell what you write with it | Remove the license or the copyright notice |

It is the [PolyForm Noncommercial 1.0.0](LICENSE.md) license plus a permission to use it for work. The full text is what counts. Because it limits sales, it is not an OSI-approved open source license.

## Contribute

Fixes, features and translations are welcome. Start with [CONTRIBUTING.md](CONTRIBUTING.md). To report a security problem, see [SECURITY.md](SECURITY.md).

| | |
|---|---|
| `Sources/GorrionCore` | Records, transcribes, corrects and pastes |
| `Sources/Gorrion` | The window, the island and the menu bar |
| [docs/arquitectura.md](docs/arquitectura.md) | How it works and what it must always do (Spanish) |
| [docs/mapa-funciones.md](docs/mapa-funciones.md) | Where each feature lives (Spanish) |
| [docs/apis.md](docs/apis.md) | Provider comparison (Spanish) |

Gorrión is built on [whisper.cpp](https://github.com/ggml-org/whisper.cpp), [FluidAudio](https://github.com/FluidInference/FluidAudio), [Silero VAD](https://github.com/snakers4/silero-vad) and [Geist](https://github.com/vercel/geist-font). See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

<p align="center"><img src="docs/media/gorrion.gif" width="440" alt="A sparrow made of dots, chirping"></p>

<p align="center">Stop whispering. Start chirping.<br><sub>© 2026 SOV GLOBAL VENTURES SL · Spain</sub></p>
