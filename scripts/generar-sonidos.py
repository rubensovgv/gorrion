import sys
import wave
from pathlib import Path

import numpy as np

SR = 44100
DIR = Path(sys.argv[1])


def t(d):
    return np.arange(int(SR * d)) / SR


def suma(total, *partes):
    x = np.zeros(int(SR * total))
    for desde, y in partes:
        i = int(SR * desde)
        x[i:i + len(y)] += y[:len(x) - i]
    return x


def barrido(f0, f1, d, armonicos=(1,), vibrato=0):
    s = t(d)
    f = np.linspace(f0, f1, len(s)) * (1 + vibrato * np.sin(2 * np.pi * 34 * s))
    fase = 2 * np.pi * np.cumsum(f) / SR
    return sum(a * np.sin((n + 1) * fase) for n, a in enumerate(armonicos)) * np.sin(np.pi * s / d) ** 2


def golpe(f, d, parciales, ataque=0.003):
    s = t(d)
    y = sum(a * np.sin(2 * np.pi * f * m * s) * np.exp(-s / c) for m, a, c in parciales)
    return y * np.minimum(1, s / ataque) * np.minimum(1, (d - s) / 0.02)


def gota(f0, f1, d):
    s = t(d)
    f = f0 + (f1 - f0) * (1 - np.exp(-s / 0.022))
    return np.sin(2 * np.pi * np.cumsum(f) / SR) * np.minimum(1, s / 0.004) * np.exp(-s / 0.035) * np.minimum(1, (d - s) / 0.02)


def consola(f, d):
    s = t(d)
    y = sum(np.sin(2 * np.pi * f * n * s) / n * np.exp(-(f * n / 2600) ** 2) for n in range(1, 16, 2))
    return y * np.minimum(1, s / 0.004) * np.exp(-s / 0.06) * np.minimum(1, (d - s) / 0.015)


MADERA = [(1, 1, 0.07), (3.93, 0.28, 0.025), (9.2, 0.07, 0.01)]
CAMPANA = [(1, 1, 0.13), (2.01, 0.35, 0.09), (3.02, 0.12, 0.05), (5.4, 0.05, 0.03)]
SUAVE = [(1, 1, 0.12), (2, 0.12, 0.08)]


def dos(voz, a, b, salto, total):
    return (suma(total, (0, voz(a)), (salto, voz(b))), suma(total, (0, voz(b)), (salto, voz(a))))


def trino(notas):
    return suma(0.24, *((i * 0.042, barrido(f, f * 1.12, 0.036, (1, 0.12)) * g) for i, (f, g) in enumerate(notas)))


SONIDOS = {
    "grave": (
        suma(0.2, (0, barrido(1150, 1500, 0.07, (1, 0.25, 0.08), 0.02)), (0.095, barrido(1350, 1900, 0.09, (1, 0.25, 0.08), 0.02))),
        suma(0.2, (0, barrido(1900, 1350, 0.08, (1, 0.25, 0.08), 0.02)), (0.1, barrido(1400, 1000, 0.09, (1, 0.25, 0.08), 0.02) * 0.8)),
    ),
    "trino": (
        trino([(2300, 0.5), (2550, 0.7), (2800, 0.85), (3050, 1), (3350, 0.9)]),
        trino([(3350, 0.9), (3050, 1), (2800, 0.85), (2550, 0.7), (2300, 0.5)]),
    ),
    "gota": (
        suma(0.24, (0, gota(420, 880, 0.12)), (0.09, gota(600, 1250, 0.14))),
        suma(0.24, (0, gota(600, 1250, 0.12)), (0.09, gota(380, 780, 0.14))),
    ),
    "madera": dos(lambda f: golpe(f, 0.26, MADERA), 523.25, 783.99, 0.085, 0.35),
    "campana": dos(lambda f: golpe(f, 0.34, CAMPANA, 0.005), 1046.5, 1568, 0.1, 0.45),
    "suave": dos(lambda f: golpe(f, 0.3, SUAVE, 0.025), 440, 659.25, 0.09, 0.4),
    "consola": (
        suma(0.27, (0, consola(523.25, 0.12)), (0.055, consola(659.25, 0.12)), (0.11, consola(1046.5, 0.16))),
        suma(0.27, (0, consola(1046.5, 0.12)), (0.055, consola(659.25, 0.12)), (0.11, consola(523.25, 0.16))),
    ),
}


def sonoridad(x):
    n = int(SR * 0.05)
    x = np.pad(x, (0, n))
    f = np.fft.rfftfreq(len(x), 1 / SR)
    f2 = f ** 2
    a = 1.2589 * 12194 ** 2 * f2 ** 2 / ((f2 + 20.6 ** 2) * np.sqrt((f2 + 107.7 ** 2) * (f2 + 737.9 ** 2)) * (f2 + 12194 ** 2) + 1e-9)
    y = np.fft.irfft(np.fft.rfft(x) * a, len(x)) ** 2
    return np.sqrt(np.convolve(y, np.ones(n) / n, "valid").max())


def leer(p):
    with wave.open(str(p)) as w:
        return np.frombuffer(w.readframes(w.getnframes()), "<i2") / 32768


ref = np.mean([sonoridad(leer(DIR / f"gorrion-{m}.wav")) for m in ("inicio", "fin")])
for nombre, par in SONIDOS.items():
    for momento, x in zip(("inicio", "fin"), par):
        x = x * min(ref / sonoridad(x), 0.92 / np.abs(x).max())
        with wave.open(str(DIR / f"{nombre}-{momento}.wav"), "wb") as w:
            w.setnchannels(1), w.setsampwidth(2), w.setframerate(SR)
            w.writeframes((x * 32767).astype("<i2").tobytes())
        print(f"{nombre}-{momento} {len(x) / SR:.2f}s pico {np.abs(x).max():.2f} sonoridad {sonoridad(x) / ref:.2f} extremos {abs(x[0]):.3f} {abs(x[-1]):.3f}")
