# ak820-linux

Aplicación de escritorio para Linux que reemplaza el programa oficial (solo Windows) del teclado
**AJAZZ AK820 Pro**: GIF de la pantalla, luces RGB, reloj y suspensión.

![Pestaña Pantalla](docs/img/pantalla.png)

| Luces | Sistema |
|---|---|
| ![Luces](docs/img/luces.png) | ![Sistema](docs/img/sistema.png) |

## Qué hace

| Función | Estado |
|---|---|
| Subir imagen, GIF o video a la pantalla (128×128, hasta 255 cuadros) | ✅ verificado en el teclado |
| Recorte, zoom, brillo, contraste, saturación y velocidad con vista previa animada | ✅ |
| Galería de lo que importas | ✅ |
| Sincronizar el reloj de la pantalla (también al conectar el cable) | ✅ verificado |
| Efectos de luz (los 20 del firmware), color, arcoíris normal o invertido, brillo, velocidad y dirección | ✅ el teclado confirma cada comando |
| Modo **Por tecla**: pintar cada tecla con el mouse, 10 plantillas (Gamer, Atardecer, Fuego…) | ✅ el teclado confirma cada comando |
| Tiempo de suspensión de las luces | 🧪 implementado, falta verificar |
| Macros y reasignar teclas | 🔍 pendiente de ingeniería inversa |

Para configurarlo, el teclado debe estar **conectado por cable USB** (`0c45:800a`). El receptor 2.4G
(`0c45:fdfd`) usa otro protocolo y no permite controlar la pantalla.

## Instalación

Necesitas Rust, GTK 4 y libadwaita (en Arch: `sudo pacman -S rust gtk4 libadwaita`).
Para usar videos, también `ffmpeg`.

```sh
git clone https://github.com/Slylem0/ak820-linux
cd ak820-linux
./install.sh
```

Esto instala `ak820-gui` (la aplicación, aparece como «AK820 Pro» en el menú) y `ak820` (línea de comandos)
en `~/.local/bin`, y la regla de udev `70-ajazz-ak820.rules`, que da acceso al teclado sin root y desactiva
el ahorro de energía USB del teclado y del receptor 2.4G (ayuda si el receptor deja de escribir).
Después de instalar la regla, desconecta y vuelve a conectar el cable.

## Línea de comandos

```sh
ak820 status                         # ¿está conectado?
ak820 time                           # pone la hora del PC en la pantalla
ak820 screen gato.gif                # sube un GIF
ak820 screen clip.mp4 --seconds 5 --fps 12 --zoom 1.3
ak820 effects                        # lista los efectos de luz
ak820 lights flowing --rainbow --brightness 4 --speed 3
ak820 lights static --color ff8f57
ak820 sleep 5                        # apagar luces tras 5 minutos (never, 1, 5, 30)
```

## Cómo está hecho

Workspace de Cargo:

- `crates/ak820-core`: el protocolo (bytes exactos, probados sin hardware), acceso por hidraw y
  conversión de imágenes, GIF y videos a cuadros RGB565.
- `crates/ak820-gui`: la aplicación, en GTK 4 + libadwaita.
- `crates/ak820-cli`: el comando `ak820`.
- `probe/`: los scripts en Python con los que se verificó el protocolo en el teclado real.

```sh
cargo test        # pruebas del protocolo, la conversión de imágenes y la distribución del teclado
```

### Protocolo (resumen)

El AK820 Pro usa un MCU Sonix y expone 4 interfaces HID:

| Interfaz | Usage page | Uso |
|---|---|---|
| 0 | 0x0001 | teclado |
| 1 | 0x000C | multimedia / NKRO / ratón |
| 2 | 0xFF68 | **datos** (reportes de salida de 4096 B) |
| 3 | 0xFF13 | **control** (feature reports de 64 B) |

- **Pantalla**: `START [04 18]` → `IMAGE_CFG [04 72 03 … nº de bloques]` → bloques de 4096 B por la
  interfaz de datos (cada uno responde `01 5A 02 00`) → `SAVE [04 02]`. La carga es una cabecera de 256 B
  (nº de cuadros + retardo por cuadro en unidades de 2 ms) seguida de los cuadros en RGB565 little-endian.
- **Hora**: `START`, `[04 28]`, `[00 01 5A AA MM DD hh mm ss 00 04 … AA 55]`, `SAVE`.
- **Luces**: `START`, `[04 13]`, `[modo R G B 0 0 0 0 colorido brillo velocidad dirección 0 0 AA 55]`, `COMMIT [04 02]`, `[04 F0]`. Colorido: 0 fijo, 1 arcoíris, 2 arcoíris invertido.
- **Por tecla**: `START` (0), `[04 23 … 09]`, 9 paquetes con 144 × `[índice R G B]` + `AA 55`, `COMMIT`, `FINISH` (0); luego el modo `0x80`.

En Linux, hidraw quita el primer byte de una escritura si es `0x00` (lo toma como report ID), así que cada
bloque se escribe con un `0x00` delante.

## Créditos

Basado en el trabajo de ingeniería inversa de:

- [aar-rafi/aks075-linux](https://github.com/aar-rafi/aks075-linux) (MIT): protocolo de la pantalla del AKS075, modelo hermano.
- [gohv/EPOMAKER-Ajazz-AK820-Pro](https://github.com/gohv/EPOMAKER-Ajazz-AK820-Pro) (MIT): luces, suspensión y hora del AK820 Pro.
- [Twyx22/ak820-center](https://github.com/Twyx22/ak820-center) (MIT): protocolo del driver oficial (modo por tecla, índices de LED, arcoíris invertido).
- [TaxMachine/ajazz-keyboard-software-linux](https://github.com/TaxMachine/ajazz-keyboard-software-linux) y
  [KyleBoyer/TFTTimeSync-node](https://github.com/KyleBoyer/TFTTimeSync-node).

## Licencia

MIT
