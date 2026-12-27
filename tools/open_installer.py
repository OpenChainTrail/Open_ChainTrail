#!/usr/bin/env python3
"""Installs one finished installer as a person would and checks that the app opens (ADR-0157).

    python3 tools/open_installer.py <folder of installers> <output folder>

Every installer in the folder that this system can install is installed and started with
`--open-check` (app/src-tauri/src/open_check.rs): the installed app itself opens its start page, a
stored trace and its graph, saves two reports and says "passed". It sends no request. Each one's
steps, its log, its reports and a picture of the screen per step are left in the output folder.
Exits 1 if one did not pass, or if there was none to install.

Meant for the build's own machines: it installs programs and does not remove them.
"""

import os
import platform
import shutil
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TRACE = ROOT / "app" / "ui" / "fixtures" / "btc_trace_forward.json"
# The app ends its own check after two minutes; this is for one that does not even get there.
LIMIT = 150
# How each step is called in `steps.txt`; all of them, in this order, or it did not pass.
STEPS = [
    "the program started",
    "the label file",
    "the start page",
    "a stored trace",
    "its graph",
    "a saved report (html)",
    "a saved report (pdf)",
]
# The kinds of installer each system can take.
KINDS = {"Linux": [".deb", ".AppImage"], "Darwin": [".dmg"], "Windows": [".exe", ".msi"]}


def run(*command, **kw):
    print("+", *command, flush=True)
    return subprocess.run([str(c) for c in command], check=True, **kw)


def one(paths, what):
    """The only path there is, or a plain refusal."""
    paths = sorted(paths)
    if len(paths) != 1:
        raise RuntimeError(f"{len(paths)} of {what} after installing: {[str(p) for p in paths]}")
    return paths[0]


def programs_in(listed):
    """The programs a package puts in /usr/bin, from `dpkg-deb -c`: its paths begin with "./" or not."""
    paths = {l.split()[-1].removeprefix("./") for l in listed.splitlines() if l.startswith("-")}
    return {Path("/") / p for p in paths if p.startswith("usr/bin/")}


def install_deb(file, _work):
    # apt, not dpkg: what the package says it needs is installed with it, as on a person's computer.
    run("sudo", "apt-get", "install", "-y", file.resolve())
    listed = run("dpkg-deb", "-c", file, capture_output=True, text=True).stdout
    return [one(programs_in(listed), "the program")]


def install_appimage(file, _work):
    file.chmod(0o755)
    # Without FUSE, which the build's machines do not have: the program unpacks itself first.
    return [file.resolve(), "--appimage-extract-and-run"]


def install_dmg(file, work):
    mount = work / "disk"
    # The image shows the licence and waits for "Agree": the answer is given here.
    run("hdiutil", "attach", file, "-nobrowse", "-readonly", "-mountpoint", mount, input=b"Y\n", env={**os.environ, "PAGER": "cat"})
    try:
        app = one(mount.glob("*.app"), "the app on the disk image")
        target = Path("/Applications") / app.name
        if target.exists():
            shutil.rmtree(target)
        run("ditto", app, target)
    finally:
        run("hdiutil", "detach", mount)
    return [one((target / "Contents" / "MacOS").iterdir(), "the program")]


def windows_program():
    places = [os.environ.get("LOCALAPPDATA"), os.environ.get("ProgramFiles")]
    found = [p for base in places if base for p in Path(base).glob("OpenChainTrail/*.exe")]
    return one([p for p in found if "uninstall" not in p.name.lower()], "the program")


def install_exe(file, _work):
    run(file, "/S")
    return [windows_program()]


def install_msi(file, _work):
    run("msiexec", "/i", file.resolve(), "/qn", "/norestart")
    return [windows_program()]


def remove(kind):
    """The .exe and the .msi install the same program: the first goes before the second comes."""
    if kind == ".exe":
        folder = windows_program().parent
        run(folder / "uninstall.exe", "/S")
        for _ in range(60):
            if not list(folder.glob("*.exe")):
                return
            time.sleep(0.5)
        raise RuntimeError(f"{folder} is still there after uninstalling")


INSTALL = {".deb": install_deb, ".AppImage": install_appimage, ".dmg": install_dmg, ".exe": install_exe, ".msi": install_msi}


def picture(path):
    """A picture of the whole screen. Only to look at afterwards: none is no failure."""
    system = platform.system()
    if system == "Linux":
        command = ["import", "-window", "root", str(path)]
    elif system == "Darwin":
        command = ["screencapture", "-x", str(path)]
    else:
        command = [
            "powershell",
            "-NoProfile",
            "-Command",
            "Add-Type -AssemblyName System.Windows.Forms,System.Drawing;"
            "$b=[System.Windows.Forms.SystemInformation]::VirtualScreen;"
            "$i=New-Object System.Drawing.Bitmap $b.Width,$b.Height;"
            "[System.Drawing.Graphics]::FromImage($i).CopyFromScreen($b.Location,[System.Drawing.Point]::Empty,$b.Size);"
            f"$i.Save('{path}')",
        ]
    try:
        subprocess.run(command, timeout=20, check=True, capture_output=True)
    except (OSError, subprocess.SubprocessError) as e:
        print(f"  no picture: {e}", flush=True)


def steps_of(folder):
    file = folder / "steps.txt"
    return file.read_text(encoding="utf-8").splitlines() if file.exists() else []


def verdict(folder):
    """None where the app passed, else why it did not."""
    file = folder / "result.txt"
    if not file.exists():
        return "the app ended, or was ended, without a result"
    text = file.read_text(encoding="utf-8").strip()
    if text != "passed":
        return text.removeprefix("failed: ")
    missing = [s for s in STEPS if s not in steps_of(folder)]
    return f"it says it passed, without: {', '.join(missing)}" if missing else None


def open_app(command, folder, limit=LIMIT, take=picture):
    """Starts the program with the check and waits for its end; why it did not pass, or None."""
    if folder.exists():
        shutil.rmtree(folder)
    folder.mkdir(parents=True)
    shutil.copy(TRACE, folder / "trace.json")
    with open(folder / "output.txt", "wb") as output:
        app = subprocess.Popen([str(c) for c in command] + ["--open-check", str(folder.resolve())], stdout=output, stderr=output)
        started, seen = time.monotonic(), 0
        while app.poll() is None:
            for step in steps_of(folder)[seen:]:
                seen += 1
                print(f"  {time.monotonic() - started:5.1f} s  {step}", flush=True)
                if seen > 2:  # the window is there from the third step on
                    take(folder / f"{seen}.png")
            if time.monotonic() - started > limit:
                take(folder / "at-the-end.png")
                app.kill()
                app.wait()
                return f"it did not end within {limit} seconds"
            time.sleep(0.2)
    why = verdict(folder)
    return why or (f"it ended with code {app.returncode}" if app.returncode else None)


def main(installers, out):
    kinds = KINDS[platform.system()]
    files = sorted((f for f in Path(installers).rglob("*") if f.suffix in kinds), key=lambda f: kinds.index(f.suffix))
    failed = []
    for file in files:
        print(f"{file.name}", flush=True)
        folder = Path(out) / file.suffix.lstrip(".")
        folder.mkdir(parents=True, exist_ok=True)
        try:
            why = open_app(INSTALL[file.suffix](file, folder), folder / "check")
            if file.suffix == ".exe" and ".msi" in {f.suffix for f in files}:
                remove(".exe")
        except (OSError, RuntimeError, subprocess.SubprocessError) as e:
            why = f"installing: {e}"
        print(f"  {'passed' if why is None else f'FAILED: {why}'}", flush=True)
        if why:
            failed.append(f"{file.name}: {why}")
            print(f"::error::{file.name} did not open: {why}", flush=True)
    missing = [k for k in kinds if k not in {f.suffix for f in files}]
    if missing:
        print(f"::error::no {' or '.join(missing)} to install in {installers}")
    return 1 if failed or missing else 0


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    sys.exit(main(sys.argv[1], sys.argv[2]))
