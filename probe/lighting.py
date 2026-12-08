"""Prueba: cambia el efecto RGB. Uso: lighting.py modo r g b [brillo 0-5] [velocidad 0-5] [arcoiris 0/1] [dir]"""
import fcntl, os, sys, time
SET = 0xC0000000 | (65 << 16) | (ord("H") << 8) | 0x06
GET = 0xC0000000 | (65 << 16) | (ord("H") << 8) | 0x07
def find(prefix):
    for e in sorted(os.listdir("/sys/class/hidraw")):
        d = f"/sys/class/hidraw/{e}/device"
        if "0C45:0000800A" in open(f"{d}/uevent").read().upper() and open(f"{d}/report_descriptor", "rb").read().startswith(prefix):
            return f"/dev/{e}"
fd = os.open(find(bytes([0x06, 0x13, 0xFF])), os.O_RDWR)
def send(p):
    b = bytearray(65); b[1:1 + len(p)] = p
    fcntl.ioctl(fd, SET, bytes(b)); time.sleep(0.04)
    r = bytearray(65)
    try: fcntl.ioctl(fd, GET, r)
    except OSError: pass
    time.sleep(0.02); return bytes(r[1:8]).hex(" ")
def ctl(cmd, b2=0, b8=1):
    p = bytearray(64); p[0] = 4; p[1] = cmd; p[2] = b2; p[8] = b8; return p
a = sys.argv[1:] + [None] * 8
mode, r, g, b = int(a[0], 0), int(a[1]), int(a[2]), int(a[3])
bright, speed = int(a[4] or 5), int(a[5] or 3)
rainbow, direction = int(a[6] or 0), int(a[7] or 0)
d = bytearray(64)
d[0], d[1], d[2], d[3] = mode, r, g, b
d[8], d[9], d[10], d[11] = rainbow, bright, speed, direction
d[14], d[15] = 0x55, 0xAA
print("START", send(ctl(0x18)))
print("MODE ", send(ctl(0x13)))
print("DATA ", send(d))
print("FIN  ", send(ctl(0xF0)))
