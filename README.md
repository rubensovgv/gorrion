<p align="center"><img src="docs/media/portada-en.webp" alt="Gorrión. Free dictation for Mac, Windows and Linux. You chirp. I type."></p>

<p align="center">
  <a href="https://gorrion.app">Website</a> ·
  <a href="#install">Install</a> ·
  <a href="#where-your-voice-goes">Privacy</a> ·
  <a href="#license">License</a> ·
  <a href="CONTRIBUTING.md">Contribute</a> ·
  <a href="README.es.md">Español</a>
</p>

# Get your ideas out faster, without the keyboard in the way

Press a shortcut, talk, and the text appears wherever your cursor is: an email, a chat, your code. Gorrión is an app for Mac, Windows and Linux. It is free, needs no account, and can run entirely on your computer.

<p align="center"><img src="docs/media/consola-en.webp" width="820" alt="The Gorrión window, with its light grey casing and a black LCD showing this month's activity"></p>

## What it does

<table>
<tr>
<td width="50%"><img src="docs/media/modelos-en.webp" alt="Models screen, with local models and API providers"></td>
<td width="50%"><h3>You pick who listens</h3>Whisper or Parakeet on your computer. Or your own key for Groq, OpenAI, ElevenLabs, Gemini, Deepgram or Mistral. One switch changes between them.</td>
</tr>
<tr>
<td><h3>You never have to say it twice</h3>Audio is saved to disk while you speak. If a model fails, Gorrión retries with another one. If the app closes, the recording is waiting in History, and so is anything you cancelled.</td>
<td><img src="docs/media/historial-en.webp" alt="History screen, with playback, copy and transcribe again"></td>
</tr>
<tr>
<td><img src="docs/media/diccionario-en.webp" alt="Dictionary screen"></td>
<td><h3>It spells names your way</h3>Select a word anywhere, press the shortcut, and every model gets it right from then on.</td>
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

| Mac | Windows and Linux | |
|---|---|---|
| <kbd>⌃</kbd> <kbd>Space</kbd> | <kbd>Ctrl</kbd> <kbd>Space</kbd> | Tap to start and stop, or hold while you talk |
| <kbd>⇧</kbd> <kbd>Esc</kbd> | <kbd>Shift</kbd> <kbd>Esc</kbd> * | Cancel. The recording stays in History |
| <kbd>⌃</kbd> <kbd>⌥</kbd> <kbd>V</kbd> | <kbd>Ctrl</kbd> <kbd>Alt</kbd> <kbd>V</kbd> | Paste the last dictation again |
| <kbd>⇧</kbd> <kbd>⌃</kbd> <kbd>Space</kbd> | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>Space</kbd> | Add the selected text to the dictionary |

You can change all of them. * On Linux with Wayland, cancel is <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>⌫</kbd>.

## Install

Download it from [Releases](https://github.com/rubensovgv/gorrion/releases/latest) for Mac, Windows and Linux.

### Mac

You need a Mac with Apple silicon and macOS 15 or later. Download [`Gorrion-1.0.1-mac-arm64.dmg`](https://github.com/rubensovgv/gorrion/releases/download/v1.0.1/Gorrion-1.0.1-mac-arm64.dmg), open it and drag Gorrión to Applications.

The app is not signed by Apple, so macOS warns you the first time you open it. Close the warning, go to **System Settings › Privacy & Security** and click **Open Anyway**. Only download it from this repository.

Then pick a model and allow two permissions:

- **Microphone**, to hear you.
- **Accessibility**, to paste the text for you. Without it, the text is copied and you paste it yourself.

#### Build it yourself

With [Xcode](https://apps.apple.com/app/xcode/id497799835) and CMake (`brew install cmake`):

```bash
git clone https://github.com/rubensovgv/gorrion.git
cd gorrion
scripts/build-app.sh --install
```

This way the app is signed on your own Mac, with a certificate that never leaves it.

### Windows

64-bit Windows 10 (1903 or later) or 11. Install it with [`Gorrion-1.0.1-x64.exe`](https://github.com/rubensovgv/gorrion/releases/download/v1.0.1/Gorrion-1.0.1-x64.exe). No administrator rights needed.

The installer is not signed, so Windows shows "Windows protected your PC". Click **More info**, then **Run anyway**. Only download it from this repository.

If the app you're typing in runs as administrator, Windows won't let Gorrión paste into it. The text is copied and Gorrión tells you.

### Linux

64-bit, with glibc 2.35 or later (Ubuntu 22.04, Debian 12, Fedora 36 and newer).

| | |
|---|---|
| [Debian, Ubuntu, Mint](https://github.com/rubensovgv/gorrion/releases/download/v1.0.1/gorrion_1.0.1_amd64.deb) | `sudo apt install ./gorrion_1.0.1_amd64.deb` |
| [Fedora](https://github.com/rubensovgv/gorrion/releases/download/v1.0.1/gorrion-1.0.1-1.x86_64.rpm) | `sudo dnf install ./gorrion-1.0.1-1.x86_64.rpm` |
| Others | Make [`Gorrion-1.0.1-x86_64.AppImage`](https://github.com/rubensovgv/gorrion/releases/download/v1.0.1/Gorrion-1.0.1-x86_64.AppImage) executable and open it |

What each desktop allows:

| | Shortcuts | Pasting | Island | Tray icon |
|---|---|---|---|---|
| X11 | Yes | Yes | Yes | Yes |
| GNOME (Wayland) | Asks the first time | Asks the first time | Yes | With the AppIndicator extension |
| KDE Plasma (Wayland) | Yes | Asks the first time | Yes | Yes |
| Sway and similar | Bind `gorrion --alternar` to a key of yours | Yes | Yes | Depends on your bar |

On GNOME, pasting needs **Allow Remote Interaction** turned on in the system prompt. On Wayland the island needs XWayland, which those desktops include.

### Uninstall

Uninstalling on Windows or Linux removes the app but keeps your dictations, settings and models. To erase them, delete `%LOCALAPPDATA%\Gorrion` or `~/.local/share/gorrion`.

The AppImage adds itself to your menu. If you delete it, also delete `~/.local/share/applications/app.gorrion.Gorrion.desktop` and the `app.gorrion.Gorrion*` icons in `~/.local/share/icons`.

To build it on Windows or Linux, see [docs/windows-linux.md](docs/windows-linux.md) (Spanish).

## Where your voice goes

| | Audio | Needs internet |
|---|---|---|
| **Local model** | Stays on your computer | Only to download the model |
| **API** | Goes to the provider you chose, with your key | Always |

If every local model fails and you have added an API key, Gorrión uses that API as a last resort and tells you. You can turn this off in Models.

On Mac, the microphone stays open between dictations so recording starts instantly, and macOS shows the orange dot. That audio only passes through 0.3 s of memory: nothing is saved or sent until you dictate. Turn it off in **Settings › Voice › Mic always ready**.

There is no Gorrión server and no analytics. API keys are kept in the system's secure store: Keychain on Mac, Credential Manager on Windows and Secret Service on Linux.

## Light on your computer

Drawing the island takes about 4% of one CPU core on an M4 Pro, and close to nothing when you're not dictating. The local model leaves memory after a while without use, sooner on 8 GB machines. On Windows and Linux it needs no graphics card: recording takes about 2% of one core, and idling 0%. The numbers, and what we tried and dropped, are in [docs/rendimiento.md](docs/rendimiento.md) (Spanish).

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
| `escritorio` | The Windows and Linux app |
| [docs/arquitectura.md](docs/arquitectura.md) | How it works and what it must always do (Spanish) |
| [docs/mapa-funciones.md](docs/mapa-funciones.md) | Where each feature lives (Spanish) |
| [docs/apis.md](docs/apis.md) | Provider comparison (Spanish) |

Gorrión is built on [whisper.cpp](https://github.com/ggml-org/whisper.cpp), [FluidAudio](https://github.com/FluidInference/FluidAudio), [Silero VAD](https://github.com/snakers4/silero-vad), [egui](https://github.com/emilk/egui) and [Geist](https://github.com/vercel/geist-font). See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

<p align="center"><img src="docs/media/gorrion.gif" width="440" alt="A sparrow made of dots, chirping"></p>

<p align="center">Stop whispering. Start chirping.<br><sub>© 2026 SOV GLOBAL VENTURES SL · Spain</sub></p>
