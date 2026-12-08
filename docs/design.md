# ak820-linux — diseño

## Por qué

El AJAZZ AK820 Pro solo se configura con un programa de Windows. La meta es una aplicación de escritorio para
Linux, open source, que haga lo mismo que la oficial: cambiar el GIF de la pantalla, los colores y las macros,
con una interfaz cómoda y no solo comandos.

## Metas

- Aplicación gráfica en **Rust** con aspecto nativo de Linux (GTK4 + libadwaita).
- Pantalla: arrastrar una imagen, GIF o video; recortar a cuadrado; vista previa animada; subir con barra de progreso.
- Iluminación: modos, color, brillo, velocidad, dirección.
- Sistema: sincronizar hora (opcional: al conectar el teclado), tiempo de suspensión.
- Macros y reasignación de teclas (fase 2, ver abajo).
- Instalable por otros (AUR primero).

## No metas

- Controlar la pantalla por 2.4G o Bluetooth (el teclado no lo permite).
- Otros modelos de AJAZZ (se puede abrir después; el núcleo queda listo para ello).

## Anti-metas

- **Nada que pueda dañar el teclado**: no se escribe firmware, nunca.
- No depender de Python ni de servicios en segundo plano para lo básico.

## Enfoques considerados

1. **Rust + GTK4/libadwaita** (elegido). Nativo, integrado con el escritorio, un solo binario.
2. Rust + egui (extender el proyecto de gohv): rápido de hacer, pero se ve como un juego, no como una app.
3. Tauri/Electron: fácil de imitar la estética oficial, pero pesado y no nativo.

## Estructura

Workspace de Cargo:

- `ak820-core`: protocolo. Encuentra las interfaces por usage page (`0xFF13` control, `0xFF68` datos),
  feature reports con `HIDIOCSFEATURE/GFEATURE`, bloques de 4096 B con prefijo `0x00` y lectura del ACK.
  Conversión a RGB565LE, cabecera de animación (≤255 cuadros, retardo en unidades de 2 ms).
- `ak820-gui`: la aplicación. La subida corre en un hilo aparte y reporta progreso; detecta cuando el teclado
  se conecta o desconecta y muestra "conéctalo por cable" si no está.
- `ak820` (CLI): los mismos comandos para scripts (`ak820 gif x.gif`, `ak820 time`).

Decodificación: crate `image` para PNG/JPG/GIF. Para video se usa `ffmpeg` si está instalado (opcional).

## Pantalla de la aplicación (borrador)

```
┌ AK820 Pro ─────────────────────────── ● conectado (cable) ┐
│ Pantalla │  ┌────────┐   Arrastra una imagen, GIF o video   │
│ Luces    │  │ vista  │   [Recorte ▢]  [Velocidad ──●──]     │
│ Sistema  │  │ previa │   Cuadros: 48 / 255  · ~47 s subida │
│ Macros   │  └────────┘   [ Subir al teclado ]  ▓▓▓▓░░ 62 %  │
└────────────────────────────────────────────────────────────┘
```

## Fase 2: macros y teclas

Nadie ha documentado este protocolo. Plan: Windows dentro de Docker con `dockur/windows` (QEMU/KVM) y el
teclado pasado por USB; se captura el tráfico desde Linux con `usbmon` + Wireshark mientras el programa
oficial graba macros y reasigna teclas; luego se reproduce en `ak820-core`.

## Lo que decide quien implemente

Estilos finos de la interfaz, nombres internos, cómo guardar la galería de GIF recientes
(`~/.local/share/ak820-linux/`), el protocolo de RGB (tomar de gohv/EPOMAKER-Ajazz-AK820-Pro y verificar en el teclado).

## Decisión de interfaz (2026-12-07)

De las tres propuestas (A Adwaita clásica, B teclado al centro, C estudio de pantalla) se tomó una mezcla:
la pestaña **Pantalla** sigue C (galería, vista previa grande, ajustes a la derecha) y **Luces** sigue B
(el AK820 Pro dibujado con su distribución real: perilla arriba a la derecha, pantalla abajo a la derecha
junto a la flecha ↑, con una simulación del efecto).
