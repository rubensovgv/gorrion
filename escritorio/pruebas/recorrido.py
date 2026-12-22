import argparse, ctypes, json, os, pathlib, re, shutil, sqlite3, subprocess, sys, tempfile, time

aqui = pathlib.Path(__file__).resolve().parent
win = sys.platform == "win32"
sys.stdout.reconfigure(encoding="utf-8")
INTERRUPTOR = 533
FRASE = "what you can do for your country"


class Linux:
    CTRL, MAYUS, ALT, ESPACIO, ESC, INTRO = "ctrl", "shift", "alt", "space", "Escape", "Return"

    def x(self, *a):
        return subprocess.run(["xdotool", *map(str, a)], capture_output=True, text=True).stdout.strip()

    def baja(self, *t):
        for k in t: self.x("keydown", k)

    def sube(self, *t):
        for k in reversed(t): self.x("keyup", k)

    def toca(self, *t): self.x("key", "+".join(t))

    def escribe(self, s): self.x("type", "--delay", "30", s)

    def ventanas(self, clase, como="--class"):
        r = []
        for w in self.x("search", "--onlyvisible", como, clase).split():
            g = subprocess.run(["xwininfo", "-id", w], capture_output=True, text=True).stdout
            n = [re.search(k + r":\s+(-?\d+)", g) for k in ("Absolute upper-left X", "Absolute upper-left Y", "Width", "Height")]
            if all(n): r.append((w, *(int(x[1]) for x in n)))
        return r

    def ventana(self):
        return max((v for v in self.ventanas("app.gorrion.Gorrion") if v[3] > 600), key=lambda v: v[3], default=None)

    def isla(self): return next(iter(self.ventanas("gorrion-isla", "--classname")), None)

    def pulsa(self, x, y): self.x("mousemove", x, y); time.sleep(0.15); self.x("click", 1)

    def aparta(self): self.x("mousemove", 5, 5)

    def delante(self): return self.x("getactivewindow", "getwindowname")

    def enfoca(self, v): self.x("windowactivate", "--sync", v[0])

    def foto(self, ruta): subprocess.run(["import", "-window", "root", str(ruta)])

    def habla(self, wav): return subprocess.Popen(["paplay", "--device=voz", str(wav)])

    def editor(self, nota):
        p = subprocess.Popen(["gedit", "--standalone", str(nota)], stderr=subprocess.DEVNULL, stdout=subprocess.DEVNULL)
        espera(lambda: self.ventanas("gedit"), 15)
        time.sleep(1)
        self.enfoca(self.ventanas("gedit")[-1])
        return p

    def medir(self, p):
        s = pathlib.Path(f"/proc/{p.pid}/stat").read_text().rsplit(")", 1)[1].split()
        mb = [l for l in pathlib.Path(f"/proc/{p.pid}/status").read_text().splitlines() if l.startswith(("RssAnon", "VmRSS"))]
        rss, anon = (int(l.split()[1]) / 1024 for l in sorted(mb, reverse=True))
        return (int(s[11]) + int(s[12])) / os.sysconf("SC_CLK_TCK"), rss, anon


class Windows:
    CTRL, MAYUS, ALT, ESPACIO, ESC, INTRO = 0x11, 0x10, 0x12, 0x20, 0x1B, 0x0D

    def __init__(self):
        self.u = ctypes.WinDLL("user32")
        ctypes.WinDLL("shcore").SetProcessDpiAwareness(2)
        self.u.GetForegroundWindow.restype = ctypes.c_void_p
        self.procesos = {}

    def tecla(self, k, fin):
        k = ord(k.upper()) if isinstance(k, str) else k
        self.u.keybd_event(k, self.u.MapVirtualKeyW(k, 0), 2 if fin else 0, 0)
        time.sleep(0.03)

    def baja(self, *t):
        for k in t: self.tecla(k, False)

    def sube(self, *t):
        for k in reversed(t): self.tecla(k, True)

    def toca(self, *t): self.baja(*t); self.sube(*t)

    def escribe(self, s):
        for c in s:
            if c.isupper(): self.toca(self.MAYUS, c)
            else: self.toca(self.ESPACIO if c == " " else c)

    def ventanas(self, clase=None, pid=None):
        r = []
        tipo = ctypes.WINFUNCTYPE(ctypes.c_bool, ctypes.c_void_p, ctypes.c_void_p)

        def ver(w, _):
            w = ctypes.c_void_p(w)
            if not self.u.IsWindowVisible(w): return True
            n, d = ctypes.create_unicode_buffer(256), ctypes.c_ulong()
            self.u.GetClassNameW(w, n, 256); self.u.GetWindowThreadProcessId(w, ctypes.byref(d))
            if (clase and n.value != clase) or (pid and d.value != pid): return True
            c, p = (ctypes.c_long * 4)(), (ctypes.c_long * 2)()
            self.u.GetClientRect(w, c); self.u.ClientToScreen(w, p)
            r.append((w, p[0], p[1], c[2], c[3]))
            return True

        self.u.EnumWindows(tipo(ver), None)
        return r

    def titulo(self, w):
        n = ctypes.create_unicode_buffer(512); self.u.GetWindowTextW(w, n, 512); return n.value

    def ventana(self):
        return next((v for v in self.ventanas() if self.titulo(v[0]) == "Gorrión" and v[3] > 600), None)

    def isla(self): return next(iter(self.ventanas("GorrionIsla")), None)

    def pulsa(self, x, y):
        self.u.SetCursorPos(x, y); time.sleep(0.15)
        self.u.mouse_event(2, 0, 0, 0, 0); time.sleep(0.05); self.u.mouse_event(4, 0, 0, 0, 0)

    def aparta(self): self.u.SetCursorPos(5, 5)

    def delante(self): return self.titulo(ctypes.c_void_p(self.u.GetForegroundWindow()))

    def enfoca(self, v):
        if self.u.GetForegroundWindow() == v[0].value: return
        self.toca(self.ALT); self.u.ShowWindow(v[0], 9); self.u.SetForegroundWindow(v[0]); time.sleep(0.4)

    def foto(self, ruta):
        subprocess.run(["powershell", "-NoProfile", "-Command", f"""Add-Type -A System.Windows.Forms,System.Drawing
Add-Type -Name U -Namespace W -MemberDefinition '[DllImport("user32.dll")] public static extern bool SetProcessDPIAware();'; [W.U]::SetProcessDPIAware() | Out-Null
$r=[Windows.Forms.SystemInformation]::VirtualScreen; $b=New-Object Drawing.Bitmap $r.Width,$r.Height
[Drawing.Graphics]::FromImage($b).CopyFromScreen($r.Location,[Drawing.Point]::Empty,$r.Size); $b.Save('{ruta}')"""])

    def habla(self, wav):
        import winsound
        winsound.PlaySound(str(wav), winsound.SND_FILENAME | winsound.SND_ASYNC)

    def editor(self, nota):
        p = subprocess.Popen(["notepad", str(nota)])
        v = espera(lambda: [v for v in self.ventanas("Notepad") if nota.stem in self.titulo(v[0])], 20)
        time.sleep(1)
        if v: self.enfoca(v[0])
        return p

    def medir(self, p):
        k = ctypes.WinDLL("kernel32"); h = ctypes.c_void_p(int(p._handle)); t = (ctypes.c_ulonglong * 4)()
        k.GetProcessTimes(h, ctypes.byref(t, 0), ctypes.byref(t, 8), ctypes.byref(t, 16), ctypes.byref(t, 24))
        m = (ctypes.c_size_t * 10)(); m[0] = 80
        k.K32GetProcessMemoryInfo(h, m, 80)
        return (t[2] + t[3]) / 1e7, m[2] / 2**20, m[9] / 2**20


def espera(f, tope=10.0):
    fin = time.time() + tope
    while True:
        r = f()
        if r or time.time() > fin: return r
        time.sleep(0.1)


a = argparse.ArgumentParser()
a.add_argument("salida"); a.add_argument("--app", required=True); a.add_argument("--modelo", required=True)
a.add_argument("--voz", required=True); a.add_argument("--bajar", action="store_true")
a.add_argument("--parte", choices=["ventana", "dictado"], required=True)
a = a.parse_args(); a.app = str(pathlib.Path(a.app).resolve())
s = Windows() if win else Linux()
salida = pathlib.Path(a.salida).resolve(); shutil.rmtree(salida, ignore_errors=True); salida.mkdir(parents=True)
datos = pathlib.Path(tempfile.mkdtemp(prefix="Gorrión de Íñigo-"))
nota = datos / "nota.txt"; nota.write_text("")
destino = datos / "Models/parakeetV3"; destino.mkdir(parents=True)
try: os.link(a.modelo, destino / pathlib.Path(a.modelo).name)
except OSError: shutil.copy(a.modelo, destino)
fallos, medidas = [], {}
registro = open(salida / "registro.txt", "w")


def bien(que, si, detalle=""):
    print(("bien · " if si else "MAL  · ") + que + ("" if si else f": {detalle}"), flush=True)
    if si: return
    fallos.append(que); s.foto(salida / f"mal-{len(fallos)}.png")
    if win or not app: return
    print(f"  proceso: {app.poll()}, ventana: {s.ventana()}, a la vista: {s.x('search', '--onlyvisible', '--name', '.')!r}", flush=True)
    if shutil.which("gdb"): subprocess.run(["sudo", "-n", "gdb", "-p", str(app.pid), "-batch", "-ex", "thread apply all bt 25"], stderr=subprocess.DEVNULL)


def abrir(*mas): return subprocess.Popen([a.app, "--data-dir", str(datos), *mas], stdout=registro, stderr=registro)


def leer(que):
    try:
        db = sqlite3.connect(datos / "Gorrion.sqlite", timeout=2)
        f = db.execute("SELECT CAST(value AS BLOB) FROM state WHERE name=?", (que,)).fetchone(); db.close()
        return json.loads(f[0]) if f else None
    except (sqlite3.Error, ValueError): return None


historial = lambda: leer("history") or []
ajustes = lambda: leer("settings") or {}


def pulsa(x, y):
    v = s.ventana(); e = min(1, v[3] / 940, v[4] / 640)
    if x > 700: x += v[3] / e - 1060
    s.pulsa(int(v[1] + x * e), int(v[2] + y * e)); time.sleep(0.35)


def pagina(i): pulsa(120, 137 + 41 * i); time.sleep(0.3)


def guardada():
    s.toca(s.CTRL, "s"); time.sleep(0.6); return nota.read_text(encoding="utf-8", errors="replace")


def cpu(p, segundos):
    c, t = s.medir(p)[0], time.time(); time.sleep(segundos)
    return round((s.medir(p)[0] - c) / (time.time() - t) * 100, 1)


app = editor = None

def ventana():
    global app
    t = time.time(); app = abrir()
    bien("abre su ventana", espera(s.ventana, 20))
    medidas["abrir_s"] = round(time.time() - t, 2)
    if not s.ventana(): print("  tardó", bool(espera(s.ventana, 60)), round(time.time() - t, 1), flush=True)
    time.sleep(6.2); s.foto(salida / "01-bienvenida.png")
    s.enfoca(s.ventana()); s.escribe("Ana"); time.sleep(0.3); s.toca(s.INTRO)
    bien("la bienvenida guarda el nombre", espera(lambda: ajustes().get("userName") == "Ana" and ajustes()["welcomed"], 5), ajustes())
    time.sleep(4.8); s.foto(salida / "02-actividad.png")
    pagina(3)
    if a.bajar:
        pulsa(813, 357); time.sleep(1); s.foto(salida / "03-bajando.png")
        bien("baja un modelo de internet", espera(lambda: list((datos / "Models/whisperBase").glob("*.bin")), 180), [str(x) for x in datos.rglob("*")])
    pulsa(330, 136)
    bien("se elige Parakeet", espera(lambda: ajustes().get("engine") == "parakeetV3", 3), ajustes().get("engine"))
    s.foto(salida / "03-modelos.png")
    for i, n in enumerate(["actividad", "historial", "diccionario", None, "atajos", "apariencia", "ajustes"]):
        if n: pagina(i); s.aparta(); time.sleep(0.4); s.foto(salida / f"pagina-{n}.png")
    pulsa(1000, INTERRUPTOR)
    bien("un ajuste se guarda", espera(lambda: ajustes().get("trailingSpace") is True, 3), ajustes().get("trailingSpace"))
    medidas["ventana_quieta_cpu"] = cpu(app, 4)
    medidas["ventana_mb"], medidas["ventana_propia_mb"] = (round(x) for x in s.medir(app)[1:])
    s.toca(s.CTRL, "w")
    bien("Ctrl+W cierra la ventana y la app sigue", espera(lambda: not s.ventana(), 5) and app.poll() is None)
    segunda = abrir()
    bien("la segunda copia termina y abre la ventana de la primera", segunda.wait(10) == 0 and espera(s.ventana, 10))
    time.sleep(1.5); s.toca(s.CTRL, "q")
    bien("Ctrl+Q sale del todo", espera(lambda: app.poll() is not None, 8) and app.returncode == 0, app.poll())
    r = subprocess.run([a.app, "--transcribe", a.voz, "--engine", "parakeetV3", "--language", "en", "--data-dir", str(datos)], capture_output=True, text=True, encoding="utf-8")
    bien("transcribe un archivo desde la terminal", FRASE in r.stdout, r.stdout + r.stderr)


def dictado():
    global app, editor, nota
    subprocess.run([a.app, "--list-models", "--data-dir", str(datos)], stdout=registro, timeout=20)
    db = sqlite3.connect(datos / "Gorrion.sqlite")
    listo = {**ajustes(), "welcomed": True, "engine": "parakeetV3", "language": "en"}
    db.execute("UPDATE state SET value=? WHERE name='settings'", (json.dumps(listo).encode(),)); db.commit(); db.close()
    app = abrir("--oculta"); time.sleep(2)
    bien("con --oculta no abre ventana", app.poll() is None and not s.ventana())
    editor = s.editor(nota)
    s.baja(s.CTRL, s.ESPACIO); time.sleep(0.6); s.habla(a.voz); time.sleep(3)
    s.foto(salida / "04-grabando.png")
    bien("la isla está y el foco sigue en el editor", s.isla() and nota.stem in s.delante(), s.delante())
    medidas["grabando_cpu"] = cpu(app, 5); time.sleep(3)
    t = time.time(); s.sube(s.CTRL, s.ESPACIO)
    hecho = espera(lambda: historial() and FRASE in historial()[0]["text"], 30)
    medidas["transcribir_s"] = round(time.time() - t, 2)
    s.foto(salida / "05-pegado.png")
    bien("mantener pulsado transcribe", hecho, historial()[:1])
    time.sleep(0.8)
    bien("pega en el editor", FRASE in guardada(), nota.read_text(errors="replace"))

    antes = len(historial())
    s.toca(s.CTRL, s.ESPACIO); time.sleep(0.6); s.habla(a.voz); time.sleep(5); s.toca(s.MAYUS, s.ESC)
    bien("cancelar guarda el audio", espera(lambda: len(historial()) > antes and historial()[0]["status"] == "cancelled", 5), historial()[:1])
    time.sleep(0.5); s.foto(salida / "06-cancelado.png")
    i = s.isla()
    if i: s.pulsa(i[1] + i[3] - 14 - 4 - 28 - 35, i[2] + i[4] // 2 - 2)
    bien("la isla lo recupera sin quitar el foco", espera(lambda: historial() and historial()[0]["status"] == "done", 15) and nota.stem in s.delante(), historial()[:1])
    s.aparta(); time.sleep(2)

    antes = len(historial())
    s.toca(s.CTRL, s.ESPACIO); time.sleep(0.6); s.habla(a.voz); time.sleep(6); app.kill(); app.wait(); time.sleep(5.5)
    app = abrir("--oculta")
    bien("tras matar el proceso recupera el dictado", espera(lambda: len(historial()) > antes and len(historial()[0]["text"].split()) > 2, 30), historial()[:1])
    time.sleep(1)

    ultima = historial()[0]["text"]
    editor.kill(); time.sleep(0.5); nota2 = datos / "otra.txt"; nota2.write_text("Kubernetes"); nota = nota2
    editor = s.editor(nota)
    s.toca(s.CTRL, "a"); time.sleep(0.4); s.toca(s.CTRL, s.MAYUS, s.ESPACIO)
    bien("añade la selección al diccionario", espera(lambda: any(x["term"] == "Kubernetes" for x in leer("terms") or []), 5), leer("terms"))
    time.sleep(0.5); s.toca(s.CTRL, s.ALT, "v"); time.sleep(1.2)
    bien("pega la última transcripción", ultima in guardada(), nota.read_text(errors="replace"))
    if not win:
        term = datos / "term.txt"
        x = subprocess.Popen(["xterm", "-e", "bash", "-c", f"read -r l; printf %s \"$l\" > '{term}'"]); espera(lambda: s.ventanas("xterm"), 8); time.sleep(0.8)
        s.toca(s.CTRL, s.ALT, "v"); time.sleep(1.2); s.toca(s.INTRO); time.sleep(0.5); x.kill()
        bien("pega en una terminal", term.exists() and ultima in term.read_text(), term.exists() and term.read_text())
    medidas["reposo_cpu"] = cpu(app, 8)
    medidas["reposo_mb"], medidas["reposo_propia_mb"] = (round(x) for x in s.medir(app)[1:])

    subprocess.run([a.app, "--data-dir", str(datos), "--alternar"], timeout=10); time.sleep(0.6); s.habla(a.voz); time.sleep(11)
    antes = len(historial()); subprocess.run([a.app, "--data-dir", str(datos), "--alternar"], timeout=10)
    bien("--alternar dicta desde fuera", espera(lambda: len(historial()) > antes and historial()[0]["text"], 20), historial()[:1])
    abrir().wait(10); time.sleep(3.2); pagina(1); s.foto(salida / "07-historial.png")
    antes = len(historial()); subprocess.run([a.app, "--data-dir", str(datos), "--alternar"], timeout=10); time.sleep(0.6); s.habla(a.voz); time.sleep(4)
    r = subprocess.run([a.app, "--data-dir", str(datos), "--salir"], timeout=20)
    bien("--salir espera a que termine", r.returncode == 0 and espera(lambda: app.poll() is not None, 2), (r.returncode, app.poll()))
    time.sleep(3); app = abrir("--oculta")
    bien("cerrar a media frase no pierde el audio", espera(lambda: len(historial()) > antes and historial()[0]["text"], 25), historial()[:1])


{"ventana": ventana, "dictado": dictado}[a.parte]()
if app.poll() is None: app.kill()
if editor: editor.kill()
medidas["archivo_mb"] = round(os.path.getsize(a.app) / 1e6, 1)
print(json.dumps(medidas), flush=True); (salida / "medidas.json").write_text(json.dumps(medidas, indent=1))
print(f"{len(fallos)} fallos"); sys.exit(bool(fallos))
