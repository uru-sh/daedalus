"""Answers the home's one question of the test: which Lemonade is for this
computer (agent/edge/src/feed/installers.rs answers it on a real one)."""
import json
import os
import socket
import sys

VERSION = "2026.52.0"
NAME = f"lemonade-embeddable-{VERSION}-ubuntu-x64.tar.gz"
PIN = {
    "version": f"v{VERSION}",
    "url": f"https://github.com/lemonade-sdk/lemonade/releases/download/v{VERSION}/{NAME}",
    "size": 9897828,
    "sha256": "8072987e5696494bd812352b0feda26c42929a16bae5497803072e9b7564af8c",
}

at = sys.argv[1]
if os.path.exists(at):
    os.unlink(at)
door = socket.socket(socket.AF_UNIX)
door.bind(at)
os.chmod(at, 0o666)
door.listen()
while True:
    one, _ = door.accept()
    asked = b""
    while more := one.recv(65536):
        asked += more
    print(asked.decode(), flush=True)
    one.sendall(json.dumps(PIN if b"emonade" in asked else None).encode())
    one.close()
