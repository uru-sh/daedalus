# An app, and the door: answers a visit with every datagram it got, and /slow
# with a line each half second.
import http.server, socket, threading, time

u = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
u.bind(("", 9998))
got = ["here"]


def keep():
    while True:
        got.append(u.recv(99).decode())


threading.Thread(target=keep, daemon=True).start()


class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        self.send_response(200)
        self.end_headers()
        if self.path == "/slow":
            for _ in range(20):
                self.wfile.write(b"line\n")
                self.wfile.flush()
                time.sleep(0.5)
        else:
            self.wfile.write(" ".join(got).encode())

    def log_message(self, *_):
        pass


http.server.ThreadingHTTPServer(("", 8080), H).serve_forever()
