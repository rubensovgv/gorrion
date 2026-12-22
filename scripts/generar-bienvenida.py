import subprocess
import sys
import tempfile
import wave
from pathlib import Path

import numpy as np
from scipy.signal import butter, fftconvolve, sosfilt

SR = 44100
DIR = Path(sys.argv[1])
azar = np.random.default_rng(7)


def t(d):
    return np.arange(int(SR * d)) / SR


def pon(pista, desde, y, pan=0.0):
    i = int(SR * desde)
    y = y[: pista.shape[1] - i]
    pista[0, i:i + len(y)] += y * np.cos((pan + 1) * np.pi / 4) * 2 ** 0.5
    pista[1, i:i + len(y)] += y * np.sin((pan + 1) * np.pi / 4) * 2 ** 0.5


def cuerda(f, d, ataque, caida, brillo):
    s = t(d)
    y = np.zeros_like(s)
    for n in range(1, 28):
        if f * n > 9000:
            break
        corte = 260 + brillo * np.exp(-s / (caida * 0.45))
        y += np.sin(2 * np.pi * f * n * s + azar.uniform(0, 6.28)) / n * np.exp(-(f * n / corte) ** 1.3)
    return y * (1 - np.exp(-s / ataque)) * np.exp(-s / caida) * np.minimum(1, (d - s) / 0.4)


def acorde(pista, desde, notas, d, ataque, caida, brillo, nivel):
    for k, (f, g) in enumerate(notas):
        for desvio, pan in ((-0.0016, -0.65), (0.0, 0.0), (0.0018, 0.65)):
            pon(pista, desde + 0.012 * k, nivel * g * cuerda(f * (1 + desvio), d, ataque, caida, brillo), pan)


def pio(f0, f1, d):
    s = t(d)
    f = np.linspace(f0, f1, len(s)) * (1 + 0.035 * np.sin(2 * np.pi * 34 * s))
    fase = 2 * np.pi * np.cumsum(f) / SR
    return (np.sin(fase) + 0.12 * np.sin(2 * fase)) * np.sin(np.pi * s / d) ** 2


def sala(pista, d, mezcla):
    s = t(d)
    cola = azar.normal(size=(2, len(s))) * np.exp(-s / (d / 5)) * np.minimum(1, s / 0.02)
    cola = sosfilt(butter(2, [180, 5200], "band", fs=SR, output="sos"), cola)
    cola /= np.sqrt((cola ** 2).sum(axis=1, keepdims=True))
    mojado = np.stack([fftconvolve(pista[c], cola[c])[: pista.shape[1]] for c in (0, 1)])
    return pista + mezcla * mojado


def guarda(nombre, pista, pico):
    pista = pista / np.abs(pista).max() * pico
    n = int(SR * 0.25)
    pista[:, -n:] *= np.linspace(1, 0, n) ** 2
    with tempfile.TemporaryDirectory() as tmp:
        wav = Path(tmp) / "a.wav"
        with wave.open(str(wav), "wb") as w:
            w.setnchannels(2)
            w.setsampwidth(2)
            w.setframerate(SR)
            w.writeframes((pista.T * 32767).astype("<i2").tobytes())
        subprocess.run(["afconvert", "-f", "m4af", "-d", "aac", "-b", "128000", str(wav), str(DIR / f"{nombre}.m4a")], check=True)


# Re mayor con novena, abierto desde el grave.
NOTAS = [(73.42, 1.0), (110.0, 0.75), (146.83, 0.7), (220.0, 0.6), (293.66, 0.5), (369.99, 0.42), (440.0, 0.3), (659.26, 0.16)]

p = np.zeros((2, int(SR * 6.2)))
s = t(0.03)
pon(p, 0.15, 0.5 * np.sin(2 * np.pi * 1900 * s) * np.exp(-s / 0.003))
s = t(0.6)
pon(p, 0.5, 1.6 * np.sin(2 * np.pi * (52 * s + 3 * (1 - np.exp(-s / 0.03)))) * np.exp(-s / 0.14))
acorde(p, 0.5, NOTAS, 5.4, 0.012, 1.7, 5200, 0.75)
for i, (f0, f1) in enumerate([(3300, 4300), (3700, 4900), (4100, 3400)]):
    pon(p, 2.55 + i * 0.13, 0.42 * pio(f0, f1, 0.085), -0.15 + 0.15 * i)
guarda("bienvenida", sala(p, 2.6, 0.5), 0.86)

p = np.zeros((2, int(SR * 3.4)))
for i, f in enumerate([293.66, 369.99, 440.0, 587.33, 659.26, 880.0]):
    pon(p, 0.05 + i * 0.075, 0.42 * cuerda(f, 1.6, 0.004, 0.42, 3800), -0.5 + 0.2 * i)
acorde(p, 1.15, [(146.83, 0.9), (220.0, 0.6), (369.99, 0.45), (587.33, 0.25)], 2.2, 0.05, 0.8, 2600, 0.6)
pon(p, 1.2, 0.35 * pio(3500, 4700, 0.08), -0.2)
pon(p, 1.32, 0.35 * pio(4200, 3500, 0.09), 0.2)
guarda("entrada", sala(p, 2.0, 0.45), 0.7)

p = np.zeros((2, int(SR * 1.5)))
for i, (f0, f1, g) in enumerate([(3300, 4300, 0.8), (3700, 4900, 1.0), (4200, 3400, 0.85)]):
    pon(p, 0.02 + i * 0.17, g * pio(f0, f1, 0.095), -0.1 + 0.1 * i)
guarda("piar", sala(p, 1.2, 0.28), 0.6)
