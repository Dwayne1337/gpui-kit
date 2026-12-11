#!/usr/bin/env python3
"""Agent-friendly CLI & Python helper for driving background Velorra apps.

Examples:
  # 1. Build with `--features debug-bridge` and launch an isolated background copy (doesn't steal focus)
  cargo build --example gallery --features debug-bridge
  velorra-debug.py launch --bin ./target/debug/examples/gallery --dir /tmp/velorra-gallery-dbg

  # 2. Navigate / resize / click / type / inspect state
  velorra-debug.py cmd --dir /tmp/velorra-gallery-dbg '{"action":"state"}'
  velorra-debug.py cmd --dir /tmp/velorra-gallery-dbg '{"action":"resize","width":980,"height":720}'
  velorra-debug.py cmd --dir /tmp/velorra-gallery-dbg '{"action":"click","x":120,"y":90}'
  velorra-debug.py cmd --dir /tmp/velorra-gallery-dbg '{"action":"key","key":"tab"}'
  velorra-debug.py cmd --dir /tmp/velorra-gallery-dbg '{"action":"type","text":"hello"}'
  velorra-debug.py state --dir /tmp/velorra-gallery-dbg

  # 3. Capture a background-window screenshot via ScreenCaptureKit (auto-compiled once)
  velorra-debug.py screenshot --dir /tmp/velorra-gallery-dbg --out /tmp/velorra-gallery-dbg/gallery.png

  # 4. Cleanly quit the background app
  velorra-debug.py quit --dir /tmp/velorra-gallery-dbg

  # 5. Verify a production release binary excludes the debug bridge
  velorra-debug.py verify-release --bin ./target/release/MyApp.app/Contents/MacOS/MyApp
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import subprocess
import sys
import time
import uuid
from pathlib import Path
from typing import Any, Iterable


TOOLS_DIR = Path(__file__).resolve().parent
CAPTURE_SWIFT = TOOLS_DIR / "capture.swift"

DEFAULT_FORBIDDEN_MARKERS: tuple[str, ...] = (
    "VELORRA_DEBUG_DIR",
    "VELORRA_BACKGROUND",
    "VELORRA_WINDOW_SIZE",
    "command.json",
    "response.json",
    "state.json",
)

_BINARY_MAGICS: tuple[bytes, ...] = (
    b"\xcf\xfa\xed\xfe",  # Mach-O 64-bit little-endian
    b"\xfe\xed\xfa\xcf",  # Mach-O 64-bit big-endian
    b"\xce\xfa\xed\xfe",  # Mach-O 32-bit little-endian
    b"\xca\xfe\xba\xbe",  # Mach-O universal/fat
    b"\x7fELF",           # ELF
    b"MZ",                # PE/Windows
)


def _is_compiled_binary(path: Path) -> bool:
    try:
        with path.open("rb") as fh:
            head = fh.read(4)
    except OSError:
        return False
    return any(head.startswith(magic) for magic in _BINARY_MAGICS)


def find_forbidden_markers(
    binary_path: str | Path,
    extra_markers: Iterable[str] = (),
) -> list[str]:
    """Return any debug-bridge marker strings present in `binary_path`."""
    data = Path(binary_path).read_bytes()
    markers = list(DEFAULT_FORBIDDEN_MARKERS)
    for marker in extra_markers:
        if marker and marker not in markers:
            markers.append(marker)
    return [marker for marker in markers if marker.encode("utf-8") in data]


def binary_has_debug_bridge(binary_path: str | Path) -> bool:
    """Return True if a compiled binary appears to contain the Velorra debug bridge."""
    path = Path(binary_path)
    if not _is_compiled_binary(path):
        return True
    data = path.read_bytes()
    return b"VELORRA_DEBUG_DIR" in data


def _write_json_atomic(path: Path, payload: dict[str, Any]) -> None:
    tmp = path.with_suffix(path.suffix + ".tmp")
    tmp.write_text(json.dumps(payload), encoding="utf-8")
    tmp.replace(path)


def ensure_capture_binary() -> Path:
    cache_dir = Path(os.environ.get("XDG_CACHE_HOME", Path.home() / ".cache")) / "velorra"
    cache_dir.mkdir(parents=True, exist_ok=True)
    digest = hashlib.sha256(CAPTURE_SWIFT.read_bytes()).hexdigest()[:12]
    binary = cache_dir / f"capture-{digest}"
    if binary.exists() and os.access(binary, os.X_OK):
        return binary
    subprocess.run(
        [
            "swiftc",
            "-O",
            "-parse-as-library",
            str(CAPTURE_SWIFT),
            "-o",
            str(binary),
        ],
        check=True,
    )
    return binary


class Session:
    """Programmatic client for a running `velorra` debug bridge directory."""

    def __init__(self, debug_dir: str | Path) -> None:
        self.dir = Path(debug_dir)
        self.command_path = self.dir / "command.json"
        self.response_path = self.dir / "response.json"
        self.state_path = self.dir / "state.json"

    def state(self) -> dict[str, Any]:
        return json.loads(self.state_path.read_text(encoding="utf-8"))

    def wait_ready(self, timeout: float = 15.0) -> dict[str, Any]:
        deadline = time.monotonic() + timeout
        while time.monotonic() < deadline:
            if self.state_path.exists():
                try:
                    data = self.state()
                    if data.get("pid"):
                        return data
                except json.JSONDecodeError:
                    pass
            time.sleep(0.05)
        raise TimeoutError(f"Timed out waiting for {self.state_path}")

    def command(self, payload: dict[str, Any], timeout: float = 10.0) -> dict[str, Any]:
        cmd = dict(payload)
        req_id = cmd.setdefault("id", uuid.uuid4().hex[:8])
        _write_json_atomic(self.command_path, cmd)
        deadline = time.monotonic() + timeout
        while time.monotonic() < deadline:
            if self.response_path.exists():
                try:
                    resp = json.loads(self.response_path.read_text(encoding="utf-8"))
                    if resp.get("id") == req_id:
                        return resp
                except json.JSONDecodeError:
                    pass
            time.sleep(0.03)
        raise TimeoutError(f"Timed out waiting for response to {cmd.get('action')!r} ({req_id})")

    def screenshot(
        self,
        out_path: str | Path,
        *,
        small: bool = False,
        scale: int = 1,
        settle_s: float = 0.25,
        refresh_resize: bool = False,
    ) -> str:
        if refresh_resize:
            viewport = self.command({"action": "state"})["result"]["viewport"]
            self.command({"action": "resize", **viewport})
        self.command({"action": "flush"})
        if settle_s > 0:
            time.sleep(settle_s)
        pid = int(self.state()["pid"])
        capture = ensure_capture_binary()
        out = Path(out_path).resolve()
        out.parent.mkdir(parents=True, exist_ok=True)
        cmd = [str(capture), str(pid), str(out), "--scale", str(scale)]
        if small:
            cmd.append("--small")
        proc = subprocess.run(cmd, check=True, capture_output=True, text=True)
        return proc.stdout.strip()

    def quit(self, timeout: float = 5.0) -> dict[str, Any]:
        return self.command({"action": "quit"}, timeout=timeout)


def cmd_launch(args: argparse.Namespace) -> int:
    binary = Path(args.bin)
    if not binary.exists():
        sys.stderr.write(f"Binary not found: {binary}\n")
        return 1
    if not binary_has_debug_bridge(binary):
        sys.stderr.write(
            f"Binary {binary} was built without the Velorra `debug-bridge` feature "
            "(missing VELORRA_DEBUG_DIR). Rebuild a test binary with `--features debug-bridge`.\n"
        )
        return 1

    debug_dir = Path(args.dir).resolve()
    debug_dir.mkdir(parents=True, exist_ok=True)
    for stale in ("command.json", "response.json", "state.json"):
        p = debug_dir / stale
        if p.exists():
            p.unlink()

    env = os.environ.copy()
    env["VELORRA_DEBUG_DIR"] = str(debug_dir)
    env["VELORRA_BACKGROUND"] = "1"
    if args.size:
        env["VELORRA_WINDOW_SIZE"] = args.size
    for item in args.env or []:
        if "=" not in item:
            raise SystemExit(f"Invalid --env entry (expected KEY=VAL): {item}")
        k, v = item.split("=", 1)
        env[k] = v

    extra = list(args.extra or [])
    if extra and extra[0] == "--":
        extra = extra[1:]

    log_path = debug_dir / "app.log"
    log_file = log_path.open("wb")
    proc = subprocess.Popen(
        [str(binary), "--background", *extra],
        env=env,
        stdout=log_file,
        stderr=subprocess.STDOUT,
        start_new_session=True,
    )

    session = Session(debug_dir)
    try:
        state = session.wait_ready(timeout=args.timeout)
    except TimeoutError as exc:
        if proc.poll() is not None:
            sys.stderr.write(f"App exited early with code {proc.returncode}. Log: {log_path}\n")
        else:
            sys.stderr.write(f"{exc}\n")
        return 1

    print(json.dumps({"pid": proc.pid, "dir": str(debug_dir), "log": str(log_path), "state": state}, indent=2))
    return 0


def cmd_send(args: argparse.Namespace) -> int:
    payload = json.loads(args.json)
    session = Session(args.dir)
    resp = session.command(payload, timeout=args.timeout)
    print(json.dumps(resp, indent=2))
    return 0 if resp.get("ok") else 1


def cmd_state(args: argparse.Namespace) -> int:
    session = Session(args.dir)
    if args.refresh:
        resp = session.command({"action": "state"}, timeout=args.timeout)
        print(json.dumps(resp.get("result", resp), indent=2))
        return 0 if resp.get("ok") else 1
    print(json.dumps(session.state(), indent=2))
    return 0


def cmd_screenshot(args: argparse.Namespace) -> int:
    session = Session(args.dir)
    info = session.screenshot(
        args.out,
        small=args.small,
        scale=args.scale,
        settle_s=args.settle,
        refresh_resize=args.refresh_resize,
    )
    print(info)
    return 0


def cmd_windows(args: argparse.Namespace) -> int:
    session = Session(args.dir)
    pid = int(session.state()["pid"])
    capture = ensure_capture_binary()
    proc = subprocess.run([str(capture), str(pid), "--list"], check=True, capture_output=True, text=True)
    print(proc.stdout.strip())
    return 0


def cmd_quit(args: argparse.Namespace) -> int:
    session = Session(args.dir)
    resp = session.quit(timeout=args.timeout)
    print(json.dumps(resp, indent=2))
    return 0 if resp.get("ok") else 1


def cmd_verify_release(args: argparse.Namespace) -> int:
    binary = Path(args.bin)
    if not binary.is_file():
        sys.stderr.write(f"Release binary not found: {binary}\n")
        return 1
    found = find_forbidden_markers(binary, extra_markers=args.extra_marker or ())
    if found:
        sys.stderr.write(
            f"FAIL: Release binary {binary} contains debug-bridge markers: {', '.join(found)}\n"
        )
        return 1
    print(f"PASS: Release binary {binary} contains no debug-bridge markers.")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description="Control & capture background Velorra desktop apps")
    sub = parser.add_subparsers(dest="subcommand", required=True)

    p_launch = sub.add_parser("launch", help="Launch an isolated background app instance")
    p_launch.add_argument("--bin", required=True, help="Path to the GPUI app binary (built with --features debug-bridge)")
    p_launch.add_argument("--dir", required=True, help="Debug bridge directory")
    p_launch.add_argument("--size", help="Initial window size override in WxH logical pixels (VELORRA_WINDOW_SIZE)")
    p_launch.add_argument("--env", action="append", help="Extra KEY=VAL environment variable")
    p_launch.add_argument("--timeout", type=float, default=15.0)
    p_launch.add_argument("extra", nargs=argparse.REMAINDER)
    p_launch.set_defaults(func=cmd_launch)

    p_cmd = sub.add_parser("cmd", help="Send a JSON command and wait for response.json")
    p_cmd.add_argument("--dir", required=True)
    p_cmd.add_argument("--timeout", type=float, default=10.0)
    p_cmd.add_argument("json", help='JSON object, e.g. \'{"action":"resize","width":980,"height":720}\'')
    p_cmd.set_defaults(func=cmd_send)

    p_state = sub.add_parser("state", help="Print state.json")
    p_state.add_argument("--dir", required=True)
    p_state.add_argument("--refresh", action="store_true", help="Force immediate state refresh")
    p_state.add_argument("--timeout", type=float, default=10.0)
    p_state.set_defaults(func=cmd_state)

    p_shot = sub.add_parser("screenshot", help="Capture a background-window PNG via ScreenCaptureKit")
    p_shot.add_argument("--dir", required=True)
    p_shot.add_argument("--out", required=True)
    p_shot.add_argument("--small", action="store_true", help="Capture floating/PiP window instead of largest window")
    p_shot.add_argument("--scale", type=int, default=1, choices=[1, 2])
    p_shot.add_argument("--settle", type=float, default=0.25, help="Seconds to wait after flushing before capture")
    p_shot.add_argument("--refresh-resize", action="store_true", help="Re-apply current viewport size before flushing occluded windows")
    p_shot.set_defaults(func=cmd_screenshot)

    p_win = sub.add_parser("windows", help="List macOS windows owned by the app PID")
    p_win.add_argument("--dir", required=True)
    p_win.set_defaults(func=cmd_windows)

    p_quit = sub.add_parser("quit", help="Cleanly quit the background app")
    p_quit.add_argument("--dir", required=True)
    p_quit.add_argument("--timeout", type=float, default=5.0)
    p_quit.set_defaults(func=cmd_quit)

    p_verify = sub.add_parser("verify-release", help="Assert a production binary contains no debug-bridge markers")
    p_verify.add_argument("--bin", required=True, help="Path to the production executable")
    p_verify.add_argument("--extra-marker", action="append", help="Additional app-specific forbidden marker string")
    p_verify.set_defaults(func=cmd_verify_release)

    args = parser.parse_args()
    return args.func(args)


if __name__ == "__main__":
    raise SystemExit(main())
