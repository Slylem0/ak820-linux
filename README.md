# ak820-linux

Control del teclado **AJAZZ AK820 Pro** en Linux, sin el programa oficial de Windows.

> Estado: **en desarrollo**. Protocolo de la pantalla y de la hora verificado en hardware real.
> Próximamente: aplicación con interfaz gráfica (GIF/imagen de la pantalla, RGB, macros).

## Qué funciona hoy

| Función | Estado |
|---|---|
| Sincronizar la hora de la pantalla | ✅ verificado |
| Subir imagen a la pantalla TFT (128×128) | ✅ verificado |
| GIF animado (hasta 255 cuadros) | ✅ verificado |
| RGB / efectos | 🚧 en camino |
| Macros / reasignar teclas | 🔍 pendiente de ingeniería inversa |
| Interfaz gráfica | 🚧 en camino |

Requiere el teclado conectado **por cable USB** (`0c45:800a`). Por el receptor 2.4G no se puede controlar la pantalla.

## Instalación (permisos)

```sh
sudo cp 70-ajazz-ak820.rules /etc/udev/rules.d/
sudo udevadm control --reload-rules && sudo udevadm trigger
```

Después desconecta y vuelve a conectar el cable. La regla da acceso a las interfaces HID al usuario con sesión activa
y desactiva el autosuspend USB del teclado y del receptor 2.4G (ayuda si el receptor deja de escribir).

## Pruebas

```sh
python3 probe/timesync.py     # pone la hora del PC en la pantalla
python3 probe/testimage.py    # sube un patrón de colores

# cualquier video o GIF → animación en la pantalla (máx. 255 cuadros)
ffmpeg -i clip.mp4 -t 4 -vf "crop=ih:ih,scale=128:128,fps=12" -pix_fmt rgb565le -f rawvideo clip.raw
python3 probe/upload_raw.py clip.raw 83   # 83 ms por cuadro
```

## Protocolo (resumen)

El AK820 Pro usa un MCU Sonix y expone 4 interfaces HID:

| Interfaz | Usage page | Uso |
|---|---|---|
| 0 | 0x0001 | teclado |
| 1 | 0x000C | multimedia / NKRO / ratón |
| 2 | 0xFF68 | **datos** (reportes de salida de 4096 B) |
| 3 | 0xFF13 | **control** (feature reports de 64 B) |

Subida de imagen: `START [04 18]` → `IMAGE_CFG [04 72 03 … nº de bloques]` → bloques de 4096 B por la
interfaz de datos (cada uno responde `01 5A 02 00`) → `SAVE [04 02]`. La carga es una cabecera de 256 B
(nº de cuadros + retardo por cuadro en unidades de 2 ms) seguida de los cuadros en RGB565 little-endian.

En Linux, hidraw quita el primer byte de una escritura si es `0x00` (lo toma como report ID), así que cada
bloque se escribe con un `0x00` delante.

## Créditos

Basado en el trabajo de ingeniería inversa de:

- [aar-rafi/aks075-linux](https://github.com/aar-rafi/aks075-linux) (MIT): protocolo de la pantalla del AKS075, modelo hermano.
- [gohv/EPOMAKER-Ajazz-AK820-Pro](https://github.com/gohv/EPOMAKER-Ajazz-AK820-Pro): RGB, suspensión y hora del AK820 Pro.
- [KyleBoyer/TFTTimeSync-node](https://github.com/KyleBoyer/TFTTimeSync-node): sincronización de hora.

## Licencia

MIT
