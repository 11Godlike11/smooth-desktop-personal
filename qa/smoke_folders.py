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

    def send_target(hwnd, target, message=0x53504451):
        # Default to the read-only probe and only talk to our own isolated WinRust child.
        payload = c.create_string_buffer(f"{target.parent}\0{target.name}\0".encode("utf-16-le"))
        packet = CopyData(message, len(payload) - 1, c.addressof(payload))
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
                    result = send_target(hwnd, target)
                    if result == 1:
                        if send_target(hwnd, other) != 0 or send_target(hwnd, target) != 1:
                            raise RuntimeError("WinRust did not distinguish the selected file from its sibling")
                        # The regular TAB_MAGIC request must replace the selection in this window.
                        if send_target(hwnd, other, 0x52585441) != 1:
                            raise RuntimeError("WinRust rejected the second selection request")
                        while time.monotonic() < deadline:
                            if send_target(hwnd, other) == 1 and send_target(hwnd, target) == 0:
                                print("WinRust confirmed both selections and rejected each unselected sibling.")
                                return
                            time.sleep(0.1)
                        raise TimeoutError("WinRust did not move the selection to the second file")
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
