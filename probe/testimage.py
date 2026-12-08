"""Prueba: sube un patrón de 128x128 (franjas de color + marcador arriba-izquierda)."""
import fcntl, os, select, time

W = H = 128
def find(prefix):
    base = "/sys/class/hidraw"
    for e in sorted(os.listdir(base)):
        d = f"{base}/{e}/device"
        if "0C45:0000800A" in open(f"{d}/uevent").read().upper() and \
           open(f"{d}/report_descriptor", "rb").read().startswith(prefix):
            return f"/dev/{e}"

SET = 0xC0000000 | (65 << 16) | (ord("H") << 8) | 0x06
GET = 0xC0000000 | (65 << 16) | (ord("H") << 8) | 0x07
ctrl = os.open(find(bytes([0x06, 0x13, 0xFF])), os.O_RDWR)
data = os.open(find(bytes([0x06, 0x68, 0xFF])), os.O_RDWR)

def send(p):
    b = bytearray(65); b[1:1 + len(p)] = p
    fcntl.ioctl(ctrl, SET, bytes(b)); time.sleep(0.04)
def ack():
    b = bytearray(65); fcntl.ioctl(ctrl, GET, b); time.sleep(0.04); return bytes(b[:12])

def rgb565(r, g, b):
    v = ((r & 0xF8) << 8) | ((g & 0xFC) << 3) | (b >> 3)
    return bytes([v & 0xFF, v >> 8])

bands = [(255, 0, 0), (0, 255, 0), (0, 0, 255), (255, 255, 255)]
px = bytearray()
for y in range(H):
    for x in range(W):
        if x < 16 and y < 16:
            c = (255, 255, 0)                  # cuadro amarillo = esquina superior izquierda
        elif x in (0, W - 1) or y in (0, H - 1):
            c = (255, 0, 255)                  # borde magenta de 1 px = límites reales
        else:
            c = bands[x * 4 // W]              # rojo | verde | azul | blanco
        px += rgb565(*c)

header = bytearray(b"\xff" * 256); header[0] = 1; header[1] = 0
payload = header + px
n = -(-len(payload) // 4096)
payload += b"\xff" * (n * 4096 - len(payload))

p = bytearray(64); p[0:2] = b"\x04\x18"; send(p); print("START", ack().hex(" "))
p = bytearray(64); p[0:3] = b"\x04\x72\x03"; p[8] = n & 0xFF; p[9] = n >> 8; send(p); print("IMAGE_CFG", ack().hex(" "))
for i in range(n):
    os.write(data, b"\x00" + bytes(payload[i * 4096:(i + 1) * 4096]))
    r, _, _ = select.select([data], [], [], 0.3)
    a = os.read(data, 64)[:4].hex(" ") if r else "sin ack"
    print(f"chunk {i + 1}/{n}: {a}")
p = bytearray(64); p[0:2] = b"\x04\x02"; send(p); print("SAVE", ack().hex(" "))
