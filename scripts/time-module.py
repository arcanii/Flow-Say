#!/usr/bin/env python3
"""Times flow-say's speech-dispatcher module, driven as speech-dispatcher
drives it, without speech-dispatcher or sound: for each message, from its
closing dot to its first `705 AUDIO`, and to its END, twice (the second
time from the audio the module keeps); then a STOP's answer, and the next
message after it.

    FLOW_SAY_HOME=$PWD/target/home scripts/time-module.py target/release/flow-say
"""

import queue
import subprocess
import sys
import threading
import time

MESSAGES = [
    ("CHAR", "a"),
    ("SPEAK", "<speak>Home</speak>"),
    ("SPEAK", "<speak>File, menu</speak>"),
    ("SPEAK", "<speak>Hello there.</speak>"),
    ("SPEAK", '<speak><mark name="0:5"/>Orca <mark name="6:12"/>screen <mark name="13:19"/>reader, <mark name="20:24"/>Flow <mark name="25:33"/>terminal <mark name="34:40"/>window.</speak>'),
    ("SPEAK", "<speak>This is a longer paragraph, the kind Say All reads. It has two sentences, so the second is made while the first is heard.</speak>"),
]


def main():
    module = subprocess.Popen([sys.argv[1], "--speech-dispatcher-module"], stdin=subprocess.PIPE, stdout=subprocess.PIPE)
    lines = queue.Queue()

    def read():
        for line in module.stdout:
            lines.put((time.monotonic(), line))
        lines.put((time.monotonic(), None))

    threading.Thread(target=read, daemon=True).start()

    def send(text):
        module.stdin.write(text.encode())
        module.stdin.flush()
        return time.monotonic()

    def until(wanted):
        while True:
            at, line = lines.get(timeout=60)
            if line is None:
                sys.exit("the module ended")
            if wanted(line):
                return at, line

    def replied(text, final):
        send(text)
        until(lambda line: line.startswith(final.encode()))

    replied("INIT\n", "299 OK")
    replied("AUDIO\naudio_output_method=server\n.\n", "203 OK AUDIO")
    replied("SET\nrate=0\nlanguage=en-us\nsynthesis_voice=NULL\n.\n", "203 OK SETTINGS RECEIVED")
    ended = lambda line: line[:3] in (b"702", b"703", b"704")
    for round_ in (1, 2):
        for kind, text in MESSAGES:
            sent = send("%s\n%s\n.\n" % (kind, text))
            first, line = until(lambda line: line.startswith(b"705-AUDIO") or ended(line))
            last = first if ended(line) else until(ended)[0]
            shown = text.replace("<speak>", "").replace("</speak>", "")
            print("%d %-5s %-36.36s first audio %4.0f ms, all of it %5.0f ms" % (round_, kind, shown, (first - sent) * 1000, (last - sent) * 1000))
    send("SPEAK\n<speak>%s</speak>\n.\n" % ("This sentence goes on and on, and it will be stopped before it ends. " * 6))
    until(lambda line: line.startswith(b"705-AUDIO"))
    stopped = send("STOP\n")
    answered, _ = until(ended)
    print("STOP answered in %.1f ms" % max(0.0, (answered - stopped) * 1000))
    sent = send("SPEAK\n<speak>Next.</speak>\n.\n")
    print("the next message's first audio %.0f ms after it" % ((until(lambda line: line.startswith(b"705-AUDIO"))[0] - sent) * 1000))
    until(ended)
    replied("QUIT\n", "210 OK QUIT")
    module.wait()


if __name__ == "__main__":
    main()
