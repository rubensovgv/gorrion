# Contributing to Gorrión

Fixes, features and translations are welcome. [En español](#colabora-con-gorrión)

1. Fork the repository and create a branch.
2. Make your change. [AGENTS.md](AGENTS.md) has the rules the code follows and [docs/mapa-funciones.md](docs/mapa-funciones.md) tells you where each feature lives.
3. Check that the app builds and its tests pass:

   ```bash
   scripts/vendor.sh
   swift test --scratch-path ~/Library/Caches/gorrion-build-test
   scripts/build-app.sh
   ```

   For the Windows and Linux app, follow [docs/windows-linux.md](docs/windows-linux.md).

4. Open a pull request that says what changes and why. Add a screenshot if it can be seen.

For a large feature, open an issue first so we can agree on the approach.

One rule comes before the rest: nothing a person dictates may ever be lost. Audio stays on disk until there is text.

Never paste API keys, recordings or private dictations in an issue.

By opening a pull request you confirm that the work is yours and you license it under the same terms as the project ([LICENSE.md](LICENSE.md)).

---

# Colabora con Gorrión

Se agradecen arreglos, funciones nuevas y traducciones.

1. Haz un fork y crea una rama.
2. Haz el cambio. En [AGENTS.md](AGENTS.md) están las reglas del código y en [docs/mapa-funciones.md](docs/mapa-funciones.md), dónde vive cada función.
3. Comprueba que la app compila y pasa las pruebas con los comandos de arriba. Para la de Windows y Linux, sigue [docs/windows-linux.md](docs/windows-linux.md).
4. Abre una pull request que explique qué cambia y por qué. Si se ve, añade una captura.

Si es una función grande, abre antes un issue y acordamos cómo hacerla.

Una regla va por delante de todas: nada de lo que alguien dicta se puede perder. El audio se queda en disco hasta que hay texto.

No pegues nunca claves de API, grabaciones ni dictados privados en un issue.

Al abrir una pull request confirmas que el trabajo es tuyo y lo cedes con las mismas condiciones del proyecto ([LICENSE.md](LICENSE.md)).
