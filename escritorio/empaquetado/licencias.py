import json, os, pathlib, re, subprocess, sys

raiz = pathlib.Path(__file__).resolve().parent.parent
sistema = {"linux": "x86_64-unknown-linux-gnu", "windows": "x86_64-pc-windows-msvc"}
VALEN = {"MIT", "Apache-2.0", "BSD-2-Clause", "BSD-3-Clause", "ISC", "Zlib", "0BSD", "CC0-1.0", "Unlicense", "Unicode-3.0", "BSL-1.0", "OFL-1.1", "Ubuntu-font-1.0", "MIT-0", "MPL-2.0", "CDLA-Permissive-2.0", "Apache-2.0 WITH LLVM-exception"}


def vale(expresion):
    e = expresion.replace("/", " OR ")
    trozos = re.sub(r"[()]", " ", e)
    for x in sorted(VALEN, key=len, reverse=True):
        trozos = re.sub(rf"(?<![\w.-]){re.escape(x)}(?![\w.-])", "1", trozos)
    otras = [x for x in re.split(r"\s+(?:OR|AND)\s+", trozos) if x.strip() != "1"]
    return not otras or (" AND " not in e and "1" in trozos.split())


destino = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else None
malas, textos, vistas = [], {}, 0
for s in sistema.values():
    m = json.loads(subprocess.run(["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", s], cwd=raiz, capture_output=True, text=True, encoding="utf-8", check=True).stdout)
    enlaces = {n["id"]: [d["pkg"] for d in n["deps"] if any(k["kind"] is None for k in d["dep_kinds"])] for n in m["resolve"]["nodes"]}
    paquetes = {p["id"]: p for p in m["packages"]}
    pila, usa = [p for p in m["workspace_members"]], set()
    while pila:
        p = pila.pop()
        if p not in usa: usa.add(p); pila += enlaces[p]
    for p in (paquetes[i] for i in usa if paquetes[i]["source"]):
        nombre = f"{p['name']} {p['version']}"
        if not p["license"] or not vale(p["license"]): malas.append(f"{nombre}: {p['license']}")
        carpeta = pathlib.Path(p["manifest_path"]).parent
        suyos = [f for f in carpeta.iterdir() if f.is_file() and re.match(r"(?i)(licen[cs]e|copying|unlicense|notice)", f.name)]
        texto = "\n\n".join(f.read_text(encoding="utf-8", errors="replace").strip() for f in sorted(suyos))
        textos.setdefault(texto or f"{p['license']}\n{p['repository'] or ''}\n{', '.join(p['authors'])}", set()).add(f"{nombre} ({p['license']})")
propios = [("whisper.cpp, ggml (MIT)", pathlib.Path(os.environ.get("GORRION_MOTOR") or raiz / "target/motor") / "LICENSE-whisper.txt"), ("Geist (OFL-1.1)", raiz / "../Sources/Gorrion/Resources/Fonts/OFL-Geist.txt"),
    ("es_ES (RLA-ES, MPL 1.1)", raiz / "nucleo/lexico/es_ES.LICENSE.md"), ("en_US (SCOWL)", raiz / "nucleo/lexico/en_US.LICENSE.txt")]
if malas: sys.exit("Licencias por revisar:\n" + "\n".join(sorted(malas)))
if destino:
    partes = [f"{n}\n\n{f.read_text(encoding='utf-8').strip()}" for n, f in propios]
    partes += ["\n".join(sorted(q)) + "".join(f"\nhttps://crates.io/crates/{x.split()[0]}/{x.split()[1]}" for x in sorted(q) if "MPL" in x) + "\n\n" + t for t, q in sorted(textos.items(), key=lambda x: min(x[1]))]
    destino.write_text(("\n\n" + "-" * 80 + "\n\n").join(partes) + "\n", encoding="utf-8")
print(f"{sum(len(q) for q in textos.values())} bibliotecas, todas compatibles")
