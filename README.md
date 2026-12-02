<div align="center">

<img src="assets/icon.png" width="112" alt="Energy Switcher">

# Energy Switcher

**Cambia y automatiza los planes de energía de Windows desde una ventana pequeña, rápida y nativa.**

<img src="https://img.shields.io/badge/Windows-10%20%7C%2011-0078D4?logo=windows&logoColor=white" alt="Windows 10 / 11">
<img src="https://img.shields.io/badge/Rust-1.75%2B-000000?logo=rust&logoColor=white" alt="Rust">
<img src="https://img.shields.io/badge/binario-~3.5%20MB-34D399" alt="Binario de ~3,5 MB">

</div>

---

Energy Switcher es una utilidad de bandeja para Windows escrita en Rust. Lee los planes de energía que ya existen en el sistema (los mismos que ves en **Panel de control → Opciones de energía**), te deja cambiar entre ellos con un clic y puede hacerlo solo según qué programas tengas abiertos.

No es un envoltorio de Electron ni de WebView: es una ventana nativa con `eframe`/`egui` y llamadas directas a `powrprof.dll`, así que arranca al instante, ocupa un único `.exe` y en reposo no consume CPU.

## Características

- **Cambio de plan instantáneo** — desplegable con todos los planes instalados en el equipo, incluidos los que hayas creado tú.
- **Acceso a la gestión nativa** — el botón *Crear o administrar planes* abre `powercfg.cpl`, donde puedes crear, duplicar y renombrar planes.
- **Reglas por proceso** — aplica un plan cuando cierto proceso **está abierto** o **deja de estarlo** (por ejemplo: `game.exe` → Alto rendimiento, y al cerrarlo → Equilibrado).
- **Plan por defecto** — el que se aplica cuando ninguna regla coincide, o «Sin cambios» para no tocar nada.
- **Bandeja del sistema** — el botón de cerrar puede dejar la app en la bandeja (por defecto) o terminar el proceso. Menú con *Abrir* y *Salir*.
- **Instancia única** — si abres la app otra vez estando ya en la bandeja, recupera esa misma ventana en lugar de lanzar una copia nueva.
- **Arranque con Windows** — un interruptor que registra la app en `HKCU\...\Run` con `--hidden`, para que empiece minimizada en la bandeja.
- **Consumo mínimo** — ~0 s de CPU en reposo y ~70 MB de memoria; sondea procesos cada 1,5 s solo si hay reglas activas.

## Instalación

1. Descarga `energy-switcher.exe` desde la [última release](../../releases/latest).
2. Colócalo donde quieras (por ejemplo `C:\Program Files\Energy Switcher\`) y ejecútalo. No hay instalador ni dependencias: es un ejecutable autónomo.
3. Si activas **Arrancar con Windows**, el registro apuntará a la ruta actual del `.exe`; si luego lo mueves, vuelve a activar la opción desde la nueva ubicación.

> Windows SmartScreen puede avisar porque el binario no está firmado. Es normal en compilaciones propias: *Más información → Ejecutar de todas formas*.

## Uso

La ventana se divide en tres pestañas.

### Energía

El plan activo aparece en la cabecera. Elige otro en el desplegable y se aplica al momento; la etiqueta de estado confirma el cambio. Si necesitas un plan nuevo, **Crear o administrar planes** abre la interfaz de Windows y, al volver, la lista se refresca sola (también cada 3 s).

### Automatización

Cada regla tiene cuatro campos:

| Campo | Significado |
| --- | --- |
| Casilla | Activa o desactiva la regla sin borrarla |
| Proceso | Nombre del ejecutable, con o sin `.exe` y sin distinguir mayúsculas (`chrome`, `chrome.exe`) |
| Condición | *está abierto* / *no está abierto* |
| Plan | Plan que se aplica cuando se cumple la condición |

Las reglas se evalúan **de arriba abajo y gana la primera que coincida**. Debajo hay un desplegable para el plan que se usa cuando ninguna regla aplica.

La automatización es *edge-triggered*: actúa cuando el objetivo cambia, no en bucle. Si aplicas un plan a mano mientras una regla sigue cumpliéndose, tu elección se respeta hasta que el estado vuelva a cambiar.

### Ajustes

- **Arrancar con Windows** — activa el autoarranque oculto en la bandeja.
- **Cerrar a la bandeja** — activado (por defecto) la X oculta la ventana y la app sigue funcionando; desactivado, la X cierra la app por completo.

Los ajustes y las reglas se guardan solos en `%APPDATA%\EnergySwitcher\config.json`:

```json
{
  "rules": [
    {
      "enabled": true,
      "process": "game.exe",
      "when_present": true,
      "plan": "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c"
    }
  ],
  "default_plan": "381b4222-f694-41f0-9685-ff5bb260df2e",
  "start_with_windows": false,
  "close_to_tray": true
}
```

Para ver los GUID de tus planes: `energy-switcher.exe --plans`.

## Línea de comandos

La app acepta unos pocos comandos de diagnóstico que no abren la ventana:

```console
energy-switcher.exe --plans        # lista los planes del sistema con su GUID
energy-switcher.exe --active       # muestra el plan activo
energy-switcher.exe --set <guid>   # cambia el plan activo
energy-switcher.exe --processes    # primeros procesos detectados
energy-switcher.exe --hidden       # arranca minimizado en la bandeja
```

## Compilar

Requisitos: [Rust](https://rustup.rs) estable y, para incrustar el icono y los metadatos del `.exe`, el compilador de recursos `rc.exe` que viene con Visual Studio Build Tools. Si no está, la compilación sigue adelante y solo avisa de que no se incrustaron los recursos.

```console
git clone https://github.com/Dvix-dev/energy-switcher.git
cd energy-switcher
cargo build --release
```

El resultado es `target/release/energy-switcher.exe`. El perfil de release usa `opt-level = "s"`, LTO, `panic = "abort"` y `strip`.

Regenerar el icono (opcional, requiere Pillow):

```console
python tools/make_icon.py
```

## Cómo funciona

| Módulo | Responsabilidad |
| --- | --- |
| `src/power.rs` | `PowerEnumerate` / `PowerReadFriendlyName` / `PowerGetActiveScheme` / `PowerSetActiveScheme` sobre `powrprof.dll`, más el manejo de GUID |
| `src/processes.rs` | Instantánea de procesos con `CreateToolhelp32Snapshot` |
| `src/scheduler.rs` | Hilo de fondo: sondea cada 1,5 s y aplica el plan solo cuando cambia el objetivo |
| `src/tray.rs` | Icono y menú con `Shell_NotifyIconW`; oculta y muestra la ventana principal |
| `src/autostart.rs` | Clave `Run` de HKCU vía `advapi32` |
| `src/config.rs` | Configuración en JSON con `serde` |
| `src/theme.rs` | Paleta y estilos de la interfaz |

Sin crates de terceros para Windows: las firmas de la API se declaran a mano, y las dependencias se reducen a `eframe`, `serde` y `serde_json`.

## Limitaciones

- Solo Windows 10 y 11.
- No crea planes propios: para eso abre la interfaz nativa de Windows, que es la fuente de verdad.
- No requiere privilegios de administrador para lo que hace (listar, cambiar y automatizar planes del usuario).
- Un único sondeo cada 1,5 s: el cambio de plan puede tardar hasta ~2 s tras abrir o cerrar el proceso.

## Autor

**David Escutia de Haro** — [@Dvix-dev](https://github.com/Dvix-dev)
