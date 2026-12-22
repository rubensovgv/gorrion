# Gorrión

App de dictado para macOS, Windows y Linux. Cómo funciona y qué tiene que cumplir, en [docs/arquitectura.md](docs/arquitectura.md). Dónde vive cada función, en [docs/mapa-funciones.md](docs/mapa-funciones.md).

- Nada de lo dictado se puede perder. El audio se queda en disco hasta que hay texto.
- `Sources/GorrionCore` es la mecánica y `Sources/Gorrion` la interfaz. Se hablan solo por `Contrato.swift`.
- `escritorio` es la app de Windows y Linux, en Rust, con la misma separación entre `nucleo` y `app`. Lee [docs/windows-linux.md](docs/windows-linux.md) antes de tocarla.
- Se compila con `--scratch-path` fuera de la carpeta del proyecto. `scripts/build-app.sh` ya lo hace.
- Sin comentarios en el código, salvo `CRÍTICO:`, `ARQUITECTURA:` o `SEGURIDAD:`.
- Textos de interfaz en español e inglés con `t("…", "…")`. Cortos y sin explicar lo que ya se ve.
- Las claves de API viven en el Llavero, o en el almacén seguro de Windows y Linux. Ni en el repositorio, ni en ajustes, ni en registros.
- Un solo color de acento, para grabar, selección y avisos.
- Los commits, en español.
