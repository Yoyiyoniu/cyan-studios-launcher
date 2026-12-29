# Cyan Studios Launcher

Lanzador nativo de Minecraft (Fabric) para Windows, Linux y macOS, escrito en Rust con GPUI. Descarga
un `.mrpack` de Cloudflare R2, lo instala y abre el juego.

- `src/`: interfaz
- `crates/launcher-core/`: modpack, sesión de Microsoft y arranque, sin interfaz
- `functions/pack-gate/`: Worker de Cloudflare que entrega el modpack

## Cloudflare

El bucket R2 `cyan-packs` es privado y solo lo lee el Worker `pack-gate`. Los comandos se ejecutan
en `functions/pack-gate`, después de `npm install`.

Publicar una versión nueva del modpack (hasta 300 MB por esta vía):

```sh
npx cf r2 objects put pack.mrpack --bucket-name cyan-packs --file ruta/al/modpack.mrpack
```

Los jugadores la reciben al abrir el launcher.

Quien tenga la dirección del Worker puede descargar el modpack: no se pide ningún código.

Publicar cambios del Worker: `npx cf deploy`.

Para montarlo en otra cuenta: `npx cf auth login`, `npx cf r2 buckets create --name cyan-packs`,
sube el modpack, despliega y cambia `DEFAULT_FUNCTION_URL` en `crates/launcher-core/src/settings.rs`.

Para probar en local, sube el modpack añadiendo `--local` al primer comando, ejecuta `npx cf dev` y
abre el launcher con `CYAN_FUNCTION_URL=http://localhost:PUERTO`.

## Inicio de sesión de Microsoft

El launcher usa la aplicación «Cyan Studios Launcher» registrada en Azure; su ID está en
`DEFAULT_AZURE_CLIENT_ID` (`crates/launcher-core/src/settings.rs`). Necesita cuentas personales,
«Allow public client flows» activado y que Mojang apruebe su acceso a la API de Minecraft:
<https://aka.ms/mce-reviewappid>. `CYAN_AZURE_CLIENT_ID` lo sustituye para pruebas.

## Desarrollo

```sh
cargo run
cargo test --workspace
npm --prefix functions/pack-gate test
```

`CYAN_LAUNCHER_HOME=/ruta` guarda los datos en otra carpeta. En Ubuntu hacen falta
`libdbus-1-dev libfontconfig-dev libwayland-dev libxcb1-dev libxkbcommon-dev libxkbcommon-x11-dev`.

## Ejecutables

```sh
cargo install cargo-packager --locked && scripts/appimage.sh   # Linux, en dist/
cargo build --release                                          # Windows y macOS, en target/release/
```

El AppImage se ejecuta sin instalar nada:
`chmod +x` y doble clic. Para repartirlo usa el que genera GitHub: uno compilado en una distribución
reciente no arranca en otras más antiguas.

GitHub Actions genera los tres en cada ejecución del CI; se descargan en «Artifacts», al final de la
página de la ejecución. No están firmados:

- Windows: si SmartScreen avisa, «Más información» → «Ejecutar de todas formas».
- macOS (solo Apple Silicon): descomprime el `.tar.gz` y, en la terminal, ejecuta
  `xattr -d com.apple.quarantine cyan-studios-launcher` y luego `./cyan-studios-launcher`.
