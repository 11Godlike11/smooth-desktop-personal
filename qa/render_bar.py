"""Render the actual views with demo data, without taking over a desktop or reading user settings."""
from pathlib import Path
import subprocess

def main():
    out = Path("samples")
    out.mkdir(exist_ok=True)
    program = Path("target/release/smooth-desktop.exe").resolve()
    views = {
        "clock-light": ["bar-personal", "light", "screen=1366x768", "set=status.two_lines=true", 'set=status.date="iso"'],
        "clock-dark": ["bar-personal", "scale=1.25", "screen=1366x768", "set=status.seconds=true"],
        "start-left": ["bar-personal", "light", "screen=1366x768", "open=start", "set=bar.start_on_left=true"],
        "start-right": ["bar-personal", "screen=1366x768", "open=start", "set=bar.start_on_left=false"],
        "logo-picker": ["settings-search", "light"],
        "ime-tip": ["bar-personal", "light", "scale=1.5", "screen=1366x768", "open=tip-ime"],
    }
    for name, (view, *options) in views.items():
        target = out / f"{name}.png"
        subprocess.run([str(program), "--render", view, str(target), "zh-cn", *options], check=True, timeout=25)
        if not target.read_bytes().startswith(b"\x89PNG\r\n\x1a\n"):
            raise ValueError(f"Invalid preview {name}")

if __name__ == "__main__":
    main()
