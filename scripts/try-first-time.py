#!/usr/bin/env python3
"""Try say's first time in a terminal of its own, by hand: a local server
stands in for GitHub (FLOW_SAY_FETCH_FROM), and each answer is typed once
its question shows. It plays sound, so it's not one of the tests.

    scripts/try-first-time.py --home <dir> --files <dir> [--slow]
                              ['<question>=<answer>'...] -- <say> [args...]

--home is FLOW_SAY_HOME: a folder with lib/, libexec/ and share/ (as
build-espeak-ng.sh and onnxruntime.sh lay them out), and a kokoro/ that's
empty for the first time. --files holds kokoro-v1.0.onnx and
voices-v1.0.bin to serve; --slow serves them at about 60 MB a second, to
watch the progress line. Each answer goes with Python's escapes (`\\r` is
Enter), for example:

    scripts/try-first-time.py --home target/first --files target/home/kokoro \\
        'address you?=Mika\\r' 'sounds: =Meeka\\r' 'sounds: =\\r' \\
        -- target/release/say "The first time is done."

What say wrote is printed after, its escapes shown as ESC, and its exit.
"""
import argparse
import functools
import http.server
import os
import pty
import select
import sys
import threading
import time


class Slow(http.server.SimpleHTTPRequestHandler):
    """Sends a megabyte at a time, sixty a second."""

    def copyfile(self, source, outputfile):
        while chunk := source.read(1 << 20):
            outputfile.write(chunk)
            time.sleep(1 / 60)

    def log_message(self, *args):
        pass


class Quiet(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *args):
        pass


def main():
    at = sys.argv.index("--") if "--" in sys.argv else len(sys.argv)
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--home", required=True)
    parser.add_argument("--files", required=True)
    parser.add_argument("--slow", action="store_true")
    parser.add_argument("steps", nargs="*")
    options = parser.parse_args(sys.argv[1:at])
    command = sys.argv[at + 1:]
    if not command:
        parser.error("give the command after --")

    handler = functools.partial(Slow if options.slow else Quiet, directory=os.path.abspath(options.files))
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    env = {name: value for name, value in os.environ.items() if not name.startswith("FLOW_")}
    env.update(FLOW_SAY_HOME=os.path.abspath(options.home), FLOW_SAY_FETCH_FROM=f"http://127.0.0.1:{server.server_port}/")

    pid, fd = pty.fork()
    if pid == 0:
        os.execvpe(command[0], command, env)
    out = b""

    def more(timeout):
        nonlocal out
        ready, _, _ = select.select([fd], [], [], timeout)
        if not ready:
            return False
        try:
            chunk = os.read(fd, 4096)
        except OSError:
            return False
        out += chunk
        return bool(chunk)

    seen = 0
    for step in options.steps:
        question, answer = step.split("=", 1)
        end = time.monotonic() + 300
        while out.find(question.encode(), seen) < 0 and time.monotonic() < end:
            more(1)
        found = out.find(question.encode(), seen)
        if found < 0:
            sys.exit(f"no {question!r} after 300 s")
        seen = found + len(question)
        os.write(fd, answer.encode().decode("unicode_escape").encode())
    while more(60):
        pass
    _, status = os.waitpid(pid, 0)
    server.shutdown()
    print(out.decode(errors="replace").replace("\x1b", "ESC").replace("\r\n", "\n").replace("\r", "\\r"), end="")
    print(f"[exit {os.waitstatus_to_exitcode(status)}]")


main()
