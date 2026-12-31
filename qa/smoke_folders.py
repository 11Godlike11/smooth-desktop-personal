"""Check the built WinRust folder and selection acknowledgement on the Windows runner."""
import ctypes as c
from ctypes import wintypes as w
import os
from pathlib import Path
import subprocess
import tempfile
import time


class CopyData(c.Structure):
    _fields_ = [("dwData", c.c_size_t), ("cbData", w.DWORD), ("lpData", c.c_void_p)]


def verify_selection(exe: Path):
    user = c.WinDLL("user32", use_last_error=True)
    find = user.FindWindowExW
    find.argtypes = [w.HWND, w.HWND, w.LPCWSTR, w.LPCWSTR]
    find.restype = w.HWND
    owner = user.GetWindowThreadProcessId
    owner.argtypes = [w.HWND, c.POINTER(w.DWORD)]
    owner.restype = w.DWORD
    send = user.SendMessageTimeoutW
    send.argtypes = [w.HWND, w.UINT, w.WPARAM, c.c_void_p, w.UINT, w.UINT, c.POINTER(c.c_size_t)]
    send.restype = c.c_ssize_t
    close = user.PostMessageW
    close.argtypes = [w.HWND, w.UINT, w.WPARAM, w.LPARAM]
    close.restype = w.BOOL

    def ours(hwnd):
        pid = w.DWORD()
        return hwnd and owner(hwnd, c.byref(pid)) and pid.value == child.pid

    def query(hwnd, target):
        # WM_COPYDATA with the read-only probe ID. Never post a navigation request.
        payload = c.create_string_buffer(f"{target.parent}\0{target.name}\0".encode("utf-16-le"))
        packet = CopyData(0x53504451, len(payload) - 1, c.addressof(payload))
        result = c.c_size_t()
        if ours(hwnd) and send(hwnd, 0x004A, 0, c.byref(packet), 0x0002, 500, c.byref(result)):
            return result.value
        return None

    with tempfile.TemporaryDirectory() as tmp:
        folder = Path(tmp).resolve() / "定位, folder"
        folder.mkdir()
        target = folder / "选择, report.txt"
        other = folder / "another.txt"
        target.touch()
        other.touch()
        env = dict(os.environ, SMOOTH_PERSONAL_HOME=str(Path(tmp) / "home"))
        # The final flag keeps the runner's already isolated test in this PID even on elevated CI.
        args = [str(exe), "--files", "--new-window", "--select", str(target), "--wr-session-child"]
        child = subprocess.Popen(args, env=env, cwd=tmp)
        hwnd = result = None
        try:
            deadline = time.monotonic() + 25
            while time.monotonic() < deadline:
                if child.poll() is not None:
                    raise RuntimeError(f"WinRust exited before selection, code {child.returncode}")
                if not ours(hwnd):
                    hwnd = None
                    while hwnd := find(None, hwnd, "RustExplorer", None):
                        if ours(hwnd):
                            break
                if hwnd:
                    result = query(hwnd, target)
                    if result == 1:
                        if query(hwnd, other) != 0 or query(hwnd, target) != 1:
                            raise RuntimeError("WinRust did not distinguish the selected file from its sibling")
                        print("WinRust confirmed the selected file and rejected its sibling.")
                        return
                time.sleep(0.1)
            raise TimeoutError(f"WinRust selection not confirmed, pid={child.pid} hwnd={hwnd} reply={result}")
        finally:
            if child.poll() is None and ours(hwnd):
                close(hwnd, 0x0010, 0, 0)  # WM_CLOSE
            try:
                child.wait(timeout=5)
            except subprocess.TimeoutExpired:
                child.kill()
                child.wait(timeout=5)
