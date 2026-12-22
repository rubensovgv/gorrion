import sys
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw

RAIZ = Path(__file__).resolve().parent.parent
VARIANTE = sys.argv[1] if len(sys.argv) > 1 else "A"
OJO = {"A": (0.492, 0.357, 0.052), "B": (0.468, 0.427, 0.056), "C": (0.517, 0.402, 0.056)}[VARIANTE]
AVE = RAIZ / "Sources/Gorrion/Resources/Ave"
K = 2


def tinta(nombre):
    g = Image.open(RAIZ / "marca" / f"{VARIANTE}-{nombre}.png").convert("L")
    return np.asarray(g.resize((g.width * K, g.height * K), Image.LANCZOS)) < 128


def guardar(mascara, color, ruta, alto):
    a = np.zeros((*mascara.shape, 4), np.uint8)
    a[..., :3] = color
    a[..., 3] = mascara * 255
    im = Image.fromarray(a, "RGBA")
    im.resize((round(im.width * alto / im.height), alto), Image.LANCZOS).save(ruta)


cuadros = {n: tinta(n) for n in ("cerrado", "medio", "abierto")}
ys, xs = np.where(np.logical_or.reduce(list(cuadros.values())))
caja = np.s_[ys.min() - 8:ys.max() + 8, xs.min() - 8:xs.max() + 8]
for n, t in cuadros.items():
    H, W = t.shape
    yy, xx = np.mgrid[:H, :W]
    ojo = (xx - OJO[0] * W) ** 2 + (yy - OJO[1] * H) ** 2 < (OJO[2] * W) ** 2
    luz = np.where(ojo, ~t, t)
    guardar(luz[caja], 243, AVE / f"lcd-{n}.png", 360)

COLS, OJO_VUELO = 82, (67, 45)
vuelo = [np.asarray(Image.open(RAIZ / f"marca/vuelo/vuelo-{i}.png").convert("L")) < 128 for i in range(1, 7)]
ys, xs = np.where(np.logical_or.reduce(vuelo))
marco = np.s_[ys.min():ys.max() + 1, xs.min():xs.max() + 1]
for i, v in enumerate(vuelo, 1):
    im = Image.fromarray((v[marco] * 255).astype(np.uint8))
    im = im.resize((COLS, round(COLS * im.height / im.width)), Image.BOX)
    luz = np.clip((np.asarray(im) / 255 - 0.18) / 0.55, 0, 1) * 255
    yy, xx = np.mgrid[:im.height, :im.width]
    d = np.hypot(xx - OJO_VUELO[0], yy - OJO_VUELO[1])
    luz[d < 2.3] = 0
    luz[d < 0.5] = 255
    Image.fromarray(luz.astype(np.uint8)).save(AVE / f"vuelo-{i}.png")

t = cuadros["cerrado"]
ys, xs = np.where(t)
logo = t[ys.min():ys.max() + 1, xs.min():xs.max() + 1][:, ::-1]
for n, nombre in (("cerrado", "marca"), ("medio", "marca-medio"), ("abierto", "marca-abierto")):
    guardar(cuadros[n][caja][:, ::-1], 18, AVE / f"{nombre}.png", 480)
guardar(logo, 0, AVE / "tinta.png", 720)

Z, S = 1024, 4


def forma(dibuja):
    i = Image.new("L", (Z * S, Z * S), 0)
    dibuja(ImageDraw.Draw(i))
    return i.resize((Z, Z), Image.LANCZOS)


icono = Image.new("RGBA", (Z, Z), (233, 233, 233, 255))
ave = Image.open(AVE / "tinta.png")
h = 730
ave = ave.resize((round(ave.width * h / ave.height), h), Image.LANCZOS)
icono.alpha_composite(ave, ((Z - ave.width) // 2, (Z - h) // 2 + 20))
icono.paste((255, 90, 23, 255), (0, 0), forma(lambda d: d.ellipse([v * S for v in (826, 130, 892, 196)], fill=255)))
icono.save(RAIZ / "marca/icono.png")
