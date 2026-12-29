"""Captures real screenshots of the Fery GPUI desktop app on Windows.

    python docs/capture_screenshots.py

Outputs (in docs/images/):
  - fery-studio-dark.png
  - fery-studio-light.png
  - fery-sync.png
  - fery-importer.png
"""

import ctypes
import ctypes.wintypes as wt
import os
import subprocess
import sys
import time
from PIL import Image, ImageGrab

ROOT = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
OUT_DIR = os.path.join(ROOT, "docs", "images")
BIN_CANDIDATES = [
    os.path.join(ROOT, "target", "release", "fery-desktop.exe"),
    os.path.join(ROOT, "release", "v0.6.0", "Fery-Portable.exe"),
]

user32 = ctypes.windll.user32
gdi32 = ctypes.windll.gdi32
# Enable per-monitor DPI awareness so GetWindowRect matches physical pixels on 125%/150% displays.
try:
    user32.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
except Exception:
    try:
        user32.SetProcessDPIAware()
    except Exception:
        pass
PW_RENDERFULLCONTENT = 2


def find_bin():
    for path in BIN_CANDIDATES:
        if os.path.exists(path):
            return path
    raise FileNotFoundError("Could not find fery-desktop.exe; build it first.")


def find_window_for_pid(pid, timeout=12.0):
    found = []
    EnumWindowsProc = ctypes.WINFUNCTYPE(ctypes.c_bool, wt.HWND, wt.LPARAM)

    def callback(hwnd, _lparam):
        if not user32.IsWindowVisible(hwnd):
            return True
        win_pid = wt.DWORD()
        user32.GetWindowThreadProcessId(hwnd, ctypes.byref(win_pid))
        if win_pid.value == pid:
            rect = wt.RECT()
            user32.GetWindowRect(hwnd, ctypes.byref(rect))
            if (rect.right - rect.left) >= 400 and (rect.bottom - rect.top) >= 300:
                found.append(hwnd)
                return False
        return True

    deadline = time.time() + timeout
    while time.time() < deadline:
        found.clear()
        user32.EnumWindows(EnumWindowsProc(callback), 0)
        if found:
            return found[0]
        time.sleep(0.2)
    return None


def is_mostly_blank(img):
    extrema = img.convert("RGB").getextrema()
    return all(lo == hi for lo, hi in extrema)


def capture_hwnd(hwnd):
    rect = wt.RECT()
    user32.GetWindowRect(hwnd, ctypes.byref(rect))
    w = rect.right - rect.left
    h = rect.bottom - rect.top

    hwnd_dc = user32.GetWindowDC(hwnd)
    mem_dc = gdi32.CreateCompatibleDC(hwnd_dc)
    bmp = gdi32.CreateCompatibleBitmap(hwnd_dc, w, h)
    old_bmp = gdi32.SelectObject(mem_dc, bmp)
    ok = user32.PrintWindow(hwnd, mem_dc, PW_RENDERFULLCONTENT)

    class BITMAPINFOHEADER(ctypes.Structure):
        _fields_ = [
            ("biSize", wt.DWORD),
            ("biWidth", wt.LONG),
            ("biHeight", wt.LONG),
            ("biPlanes", wt.WORD),
            ("biBitCount", wt.WORD),
            ("biCompression", wt.DWORD),
            ("biSizeImage", wt.DWORD),
            ("biXPelsPerMeter", wt.LONG),
            ("biYPelsPerMeter", wt.LONG),
            ("biClrUsed", wt.DWORD),
            ("biClrImportant", wt.DWORD),
        ]

    bmi = BITMAPINFOHEADER()
    bmi.biSize = ctypes.sizeof(BITMAPINFOHEADER)
    bmi.biWidth = w
    bmi.biHeight = -h
    bmi.biPlanes = 1
    bmi.biBitCount = 32
    bmi.biCompression = 0

    buf = ctypes.create_string_buffer(w * h * 4)
    gdi32.GetDIBits(mem_dc, bmp, 0, h, buf, ctypes.byref(bmi), 0)
    gdi32.SelectObject(mem_dc, old_bmp)
    gdi32.DeleteObject(bmp)
    gdi32.DeleteDC(mem_dc)
    user32.ReleaseDC(hwnd, hwnd_dc)

    img = Image.frombuffer("RGBA", (w, h), buf, "raw", "BGRA", 0, 1).convert("RGB")
    if not ok or is_mostly_blank(img):
        user32.SetForegroundWindow(hwnd)
        time.sleep(0.35)
        img = ImageGrab.grab(bbox=(rect.left, rect.top, rect.right, rect.bottom))
    return img


def capture_one(exe, args, out_path):
    proc = subprocess.Popen([exe, *args])
    try:
        hwnd = find_window_for_pid(proc.pid)
        if not hwnd:
            raise RuntimeError(f"Timed out waiting for Fery window ({args})")
        time.sleep(1.5)
        img = capture_hwnd(hwnd)
        img.save(out_path, optimize=True)
        print(f"Saved {out_path} ({img.width}x{img.height}, blank={is_mostly_blank(img)})")
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=3)
        except subprocess.TimeoutExpired:
            proc.kill()


def main():
    exe = find_bin()
    os.makedirs(OUT_DIR, exist_ok=True)
    shots = [
        (["--demo", "--theme", "dark"], "fery-studio-dark.png"),
        (["--demo", "--theme", "light"], "fery-studio-light.png"),
        (["--demo", "--theme", "dark", "--modal", "sync"], "fery-sync.png"),
        (["--demo", "--theme", "dark", "--modal", "importer"], "fery-importer.png"),
    ]
    for args, fname in shots:
        capture_one(exe, args, os.path.join(OUT_DIR, fname))


if __name__ == "__main__":
    main()
