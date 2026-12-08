#!/bin/sh
# Instala ak820 y ak820-gui para el usuario actual (sin root), y la regla de udev (pide contraseña).
set -e
cd "$(dirname "$0")"
cargo build --release
mkdir -p "$HOME/.local/bin" "$HOME/.local/share/applications"
install -m755 target/release/ak820 target/release/ak820-gui "$HOME/.local/bin/"
install -m644 data/io.github.slylem0.AK820.desktop "$HOME/.local/share/applications/"
if [ ! -f /etc/udev/rules.d/70-ajazz-ak820.rules ]; then
    echo "Instalando la regla de udev (necesita permisos de administrador)…"
    sudo install -m644 70-ajazz-ak820.rules /etc/udev/rules.d/
    sudo udevadm control --reload-rules && sudo udevadm trigger
fi
echo "Listo: busca «AK820 Pro» en tu menú de aplicaciones o ejecuta ak820-gui"
