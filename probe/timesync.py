"""Prueba: sincroniza la hora del AK820 Pro (protocolo Sonix, igual que AKS075)."""
import fcntl, os, sys, time
from datetime import datetime

def find(usage_page_bytes):
    base = "/sys/class/hidraw"
    for e in sorted(os.listdir(base)):
        d = f"{base}/{e}/device"
        if "0C45:0000800A" not in open(f"{d}/uevent").read().upper():
            continue
        if open(f"{d}/report_descriptor", "rb").read().startswith(usage_page_bytes):
            return f"/dev/{e}"
    return None

SET = lambda n: 0xC0000000 | (n << 16) | (ord("H") << 8) | 0x06
GET = lambda n: 0xC0000000 | (n << 16) | (ord("H") << 8) | 0x07

ctrl = find(bytes([0x06, 0x13, 0xFF]))
print("control:", ctrl)
fd = os.open(ctrl, os.O_RDWR)

def send(payload):
    buf = bytearray(65); buf[1:1 + len(payload)] = payload
    fcntl.ioctl(fd, SET(65), bytes(buf)); time.sleep(0.04)

def get():
    buf = bytearray(65)
    fcntl.ioctl(fd, GET(65), buf); time.sleep(0.04)
    return bytes(buf)

def cmd(c, enable=True):
    p = bytearray(64); p[0] = 0x04; p[1] = c
    if enable: p[8] = 1
    return p

print("estado inicial:", get()[:16].hex(" "))
now = datetime.now()
send(cmd(0x18))
send(cmd(0x28)); print("ack TIME_CFG:", get()[:12].hex(" "))
d = bytearray(64)
d[0:11] = bytes([0x00, 0x01, 0x5A, now.year - 2000, now.month, now.day, now.hour, now.minute, now.second, 0, 0x04])
d[62], d[63] = 0xAA, 0x55
send(d)
send(cmd(0x02, enable=False)); print("ack SAVE:", get()[:12].hex(" "))
print("hora enviada:", now.strftime("%Y-%m-%d %H:%M:%S"))
