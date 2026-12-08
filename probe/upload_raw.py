"""Sube cuadros 128x128 RGB565LE crudos (p. ej. de ffmpeg -pix_fmt rgb565le -f rawvideo) a la pantalla.

Uso: upload_raw.py archivo.raw [ms_por_cuadro]
"""
import fcntl, os, select, sys, time

FRAME = 128 * 128 * 2
SET = 0xC0000000 | (65 << 16) | (ord("H") << 8) | 0x06
GET = 0xC0000000 | (65 << 16) | (ord("H") << 8) | 0x07

def find(prefix):
    base = "/sys/class/hidraw"
    for e in sorted(os.listdir(base)):
        d = f"{base}/{e}/device"
        if "0C45:0000800A" in open(f"{d}/uevent").read().upper() and \
           open(f"{d}/report_descriptor", "rb").read().startswith(prefix):
            return f"/dev/{e}"
    sys.exit("AK820 no encontrado (¿conectado por cable?)")

raw = open(sys.argv[1], "rb").read()
delay = int(sys.argv[2]) if len(sys.argv) > 2 else 83
frames = min(len(raw) // FRAME, 255)
ctrl = os.open(find(bytes([0x06, 0x13, 0xFF])), os.O_RDWR)
data = os.open(find(bytes([0x06, 0x68, 0xFF])), os.O_RDWR)

def cmd(p):
    b = bytearray(65); b[1:1 + len(p)] = p
    fcntl.ioctl(ctrl, SET, bytes(b)); time.sleep(0.04)
    b = bytearray(65); fcntl.ioctl(ctrl, GET, b); time.sleep(0.04)

header = bytearray(b"\xff" * 256); header[0] = frames
for i in range(frames):
    header[1 + i] = 0 if frames == 1 else max(1, min(255, delay // 2))
payload = header + raw[:frames * FRAME]
n = -(-len(payload) // 4096)
payload += b"\xff" * (n * 4096 - len(payload))

cmd(b"\x04\x18")
cmd(bytes([0x04, 0x72, 0x03, 0, 0, 0, 0, 0, n & 0xFF, n >> 8]))
fails = 0
for i in range(n):
    os.write(data, b"\x00" + bytes(payload[i * 4096:(i + 1) * 4096]))
    if select.select([data], [], [], 0.3)[0]:
        os.read(data, 64)
    else:
        fails += 1
    print(f"\r{frames} cuadros · bloque {i + 1}/{n}", end="", flush=True)
cmd(b"\x04\x02")
print(f"\nlisto ({fails} bloques sin ack)")
