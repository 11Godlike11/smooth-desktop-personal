"""Render the actual views with demo data, without taking over a desktop or reading user settings."""
from pathlib import Path
import subprocess

def main():
    out = Path("samples")
    out.mkdir(exist_ok=True)
    program = Path("target/release/smooth-desktop.exe").resolve()
    views = {
        "equal-height": ["bar-personal", "light", "screen=1366x768", "set=bar.same_height=true"],
        "square-controls": ["settings-keys", "light", "set=look.corners=0.0", "scroll=230"],
        "clock-light": ["bar-personal", "light", "screen=1366x768", "set=status.two_lines=true", 'set=status.date="iso"'],
        "clock-dark": ["bar-personal", "scale=1.25", "screen=1366x768", "set=status.seconds=true"],
        "tray-flat": ["tray-bar", "screen=1366x768", "set=bar.tray_arrow=true"],
        "tray-light": ["tray-bar", "light", "scale=1.25", "screen=1366x768"],
        "tray-floating": ["tray-bar", "screen=1366x768", 'set=bar.backing="off"'],
        "clipboard-floating": ["bar-personal", "light", "screen=1366x768", "open=clips"],
        "clipboard-middle": ["clips", 'set=general.clips_at="middle"'],
        "clipboard-photos": ["clips-pictures", "light", "scale=1.25"],
        "calendar-spring": ["calendar-spring", "light", "scale=1.25"],
        "calendar-makeup": ["calendar-makeup", "screen=960x540"],
        "calendar-week": ["calendar-week", "light", "screen=1366x768"],
        "calendar-unknown": ["calendar-unknown"],
        "capture-strip": ["snip", "light", "scale=1.5"],
        "shortcuts": ["settings-keys", "light", "screen=1366x768", "scroll=230"],
        "logo-picker": ["settings-search", "light"],
        "ime-tip": ["bar-personal", "light", "scale=1.5", "screen=1366x768", "open=tip-ime"],
        "notification-driver-light": ["bar-panels", "light", "scale=1.25", "screen=1366x768", "open=note-driver"],
        "notification-driver-dark": ["bar-panels", "screen=1366x768", "open=note-driver"],
        "notification-meeting": ["bar-panels", "scale=1.5", "screen=1366x768", "open=note-meeting"],
    }
    # Render matching pairs so the app icons and drop position can be compared directly.
    starts = {
        "start-left": ["bar-personal", "light", "screen=1366x768", "set=bar.start_on_left=true"],
        "start-right": ["bar-personal", "screen=1366x768", "set=bar.start_on_left=false"],
        "start-moved": ["bar-personal-moved", "light", "screen=1024x640", "scale=1.25", 'set=search.start_at="middle"'],
    }
    for name, options in starts.items():
        views[name + "-closed"] = options
        views[name] = [*options, "open=start-logo"]
    # Use the same taskbar for each pair, including pins and the overflow arrow.
    panels = {
        "tray-popup": ["widget-tray", "light"],
        "clock-popup": ["calendar", "light", "scale=1.25"],
        "quick-popup": ["quick", "scale=1.5"],
        "cpu-popup": ["widget-cpu", 'set=bar.edge="top"'],
        "home-popup": ["home", "light", 'set=bar.backing="off"'],
    }
    for name, (panel, *options) in panels.items():
        closed = ["bar-panels", "screen=1366x768", *options]
        views[name + "-closed"] = closed
        views[name] = [*closed, f"open={panel}"]
    for name, (view, *options) in views.items():
        target = out / f"{name}.png"
        subprocess.run([str(program), "--render", view, str(target), "zh-cn", *options], check=True, timeout=25)
        if not target.read_bytes().startswith(b"\x89PNG\r\n\x1a\n"):
            raise ValueError(f"Invalid preview {name}")

if __name__ == "__main__":
    main()
