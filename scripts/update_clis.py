"""Maintain installed AI command-line tools on macOS without starting a model."""
import argparse
import datetime
import json
import os
from pathlib import Path
import plistlib
import re
import shutil
import subprocess
import sys

HOME = Path.home()
LABEL = "local.doom.cli-updates"
PACKAGES = {
    "codex": "@openai/codex",
    "claude": "@anthropic-ai/claude-code",
    "gemini": "@google/gemini-cli",
}


def run(*args):
    return subprocess.run(args, check=True, text=True, stdout=subprocess.PIPE,
                          stdin=subprocess.DEVNULL, timeout=600).stdout.strip()


def version(value):
    match = re.search(r"(?<![\w.])(\d+)\.(\d+)\.(\d+)(?![\w.-])", value)
    if not match:
        raise ValueError(f"cannot compare stable version: {value!r}")
    return tuple(map(int, match.groups()))


def update(name, package):
    path = shutil.which(name)
    if not path:
        return "not installed on PATH"
    binary = Path(path).resolve()
    before = run(path, "--version")
    brew = shutil.which("brew")
    if brew and any(p in binary.parts for p in ("Cellar", "Caskroom")):
        for directory, flag in (("Caskroom", "--cask"), ("Cellar", "--formula")):
            root = Path(run(brew, "--prefix")) / directory
            if root in binary.parents:
                token = binary.relative_to(root).parts[0]
                allowed = {"codex": ("codex",), "claude": ("claude-code", "claude-code@latest"),
                           "gemini": ("gemini-cli",)}
                if token in allowed[name]:
                    run(brew, "upgrade", flag, token)
                    return f"{before} -> {run(path, '--version')}"
    if name == "claude" and HOME / ".local/share/claude/versions" in binary.parents:
        run(path, "update")
    else:
        native = name == "codex" and HOME / ".codex/packages/standalone" in binary.parents
        if not native:
            npm = shutil.which("npm")
            if not npm or Path(run(npm, "root", "-g")).resolve() / package not in binary.parents:
                raise ValueError(f"unrecognized installation: {binary}")
        metadata = run("/usr/bin/curl", "-fsSL", "--max-time", "30",
                       f"https://registry.npmjs.org/{package}/latest")
        latest = json.loads(metadata)["version"]
        if version(before) >= version(latest):
            return f"{before} (current)"
        if native:
            run(path, "update")
        else:
            run(npm, "install", "-g", f"{package}@{latest}")
        after = run(path, "--version")
        if version(after) < version(latest):
            raise ValueError(f"expected {latest}, found {after}")
        return f"{before} -> {after}"
    return f"{before} -> {run(path, '--version')}"


def install():
    plist = HOME / "Library/LaunchAgents" / (LABEL + ".plist")
    log = HOME / "Library/Logs" / (LABEL + ".log")
    plist.parent.mkdir(parents=True, exist_ok=True)
    log.parent.mkdir(parents=True, exist_ok=True)
    dirs = [str(HOME / ".local/bin"), "/opt/homebrew/bin", "/usr/local/bin"]
    for name in (*PACKAGES, "npm", "node"):
        path = shutil.which(name)
        if path and str(Path(path).parent) not in dirs:
            dirs.append(str(Path(path).parent))
    with plist.open("wb") as stream:
        plistlib.dump({
            "Label": LABEL,
            "ProgramArguments": ["/usr/bin/python3", str(Path(__file__).resolve())],
            "StartCalendarInterval": {"Hour": 9, "Minute": 0},
            "EnvironmentVariables": {"PATH": ":".join(dirs + ["/usr/bin", "/bin", "/usr/sbin", "/sbin"])},
            "StandardOutPath": str(log), "StandardErrorPath": str(log),
        }, stream)
    domain = f"gui/{os.getuid()}"
    if subprocess.run(["launchctl", "print", f"{domain}/{LABEL}"],
                      stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL).returncode == 0:
        run("launchctl", "bootout", f"{domain}/{LABEL}")
    run("launchctl", "bootstrap", domain, str(plist))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--install", action="store_true", help="schedule daily at 09:00 local time")
    if parser.parse_args().install:
        install()
    else:
        failed = False
        for cli, pkg in PACKAGES.items():
            try:
                result = update(cli, pkg)
            except (OSError, ValueError, KeyError, subprocess.SubprocessError) as error:
                result = f"error: {error}"
                failed = True
            print(datetime.datetime.now().isoformat(timespec="seconds"), cli, result, flush=True)
        sys.exit(int(failed))
