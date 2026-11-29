#!/usr/bin/env python3
"""Print the path to mrbc at the revision used by the upstream test suite."""
import os
from pathlib import Path
import subprocess
import sys
from contextlib import contextmanager

ROOT = Path(__file__).resolve().parents[1]
REVISION = "891d1d9dc90f1578eedd1003d645250d94eb07e9"


def run(*command, cwd, env=None):
    subprocess.run(command, cwd=cwd, env=env, stdout=sys.stderr, check=True)


@contextmanager
def build_lock(path):
    # Direct cargo invocations and the reporting tool can share a target dir.
    with path.open("a+b") as lock:
        if os.name == "nt":
            import msvcrt
            if lock.tell() == 0:
                lock.write(b"\0")
                lock.flush()
            lock.seek(0)
            msvcrt.locking(lock.fileno(), msvcrt.LK_LOCK, 1)
        else:
            import fcntl
            fcntl.flock(lock, fcntl.LOCK_EX)
        yield


def compiler():
    override = os.environ.get("MRUBYEDGE_SPEC_MRBC")
    if override:
        return Path(override).resolve(strict=True)

    target = ROOT / os.environ.get("CARGO_TARGET_DIR", "target") / "mruby-spec-compiler"
    target.mkdir(parents=True, exist_ok=True)
    with build_lock(target / "build.lock"):
        source = target / REVISION
        binary = source / "build/mrbc/bin" / ("mrbc.exe" if os.name == "nt" else "mrbc")
        if binary.is_file():
            return binary
        source.mkdir(exist_ok=True)
        run("git", "init", "-q", cwd=source)
        run("git", "fetch", "--depth=1", "https://github.com/mruby/mruby.git", REVISION, cwd=source)
        run("git", "checkout", "--detach", REVISION, cwd=source)
        run("git", "submodule", "update", "--init", "--depth=1", cwd=source)
        run("rake", "-j4", cwd=source, env={**os.environ, "MRUBY_CONFIG": "build_config/mrbc.rb"})
        return binary.resolve(strict=True)


if __name__ == "__main__":
    print(compiler())
