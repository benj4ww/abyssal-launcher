# Abyssal Client

Launcher de Minecraft Java en Rust (`eframe`) + mod de rendimiento y HUD para Fabric 1.21.1.

## Características
- **Launcher estilo Prism:** gestión de instancias, inspector lateral, perfiles JVM y soporte de mods/shaders desde Modrinth.
- **Modpacks locales por código:** exporta e importa configuraciones de instancias con un código `ABYSSAL-PACK:...`.
- **Auto-updater:** actualización automática desde GitHub Releases.
- **Discord Rich Presence:** estado dinámico en Discord.
- **Cliente Fabric 1.21.1:** HUD personalizable, crosshair custom, optimizaciones de rendimiento y pantalla de inicio animada.

## Compilación
```powershell
# Compilar mod (Fabric 1.21.1)
cd larp-mod
..\.tools\gradle\bin\gradle.bat build

# Compilar launcher
cargo build --release --manifest-path launcher\Cargo.toml
```
