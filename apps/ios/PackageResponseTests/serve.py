#!/usr/bin/env python3
"""Serve the real release fixture with three adverse HTTPS responses."""

import argparse
import http.server
from pathlib import Path
import ssl


def serve(asset, cert, key):
    length = asset.stat().st_size

    class Handler(http.server.BaseHTTPRequestHandler):
        protocol_version = "HTTP/1.1"

        def do_GET(self):
            if self.path not in ("/no-length", "/oversized-length", "/overlong-body"):
                self.send_error(404)
                return
            self.send_response(200)
            self.send_header("Connection", "close")
            if self.path == "/oversized-length":
                self.send_header("Content-Length", str(length + 1))
            elif self.path == "/overlong-body":
                self.send_header("Content-Length", str(length))
            self.end_headers()
            self.close_connection = True
            with asset.open("rb") as source:
                if self.path != "/overlong-body":
                    try:
                        self.wfile.write(source.read(1024))
                    except OSError:
                        pass  # The client may close while the response is still being sent.
                    return
                remaining = length - 512
                while remaining:
                    chunk = source.read(min(remaining, 1 << 20))
                    if not chunk:
                        raise OSError("Fixture changed during the transfer")
                    self.wfile.write(chunk)
                    remaining -= len(chunk)
                tail = source.read(512)
                excess = b"extra"
                self.wfile.write(tail + excess)
                print(f"Sent {length + len(excess)} bytes with declared length {length}", flush=True)

    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    context.load_cert_chain(cert, key)
    server.socket = context.wrap_socket(server.socket, server_side=True)
    print(f"https://127.0.0.1:{server.server_port}", flush=True)
    server.serve_forever()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("asset", type=Path)
    parser.add_argument("cert", type=Path)
    parser.add_argument("key", type=Path)
    args = parser.parse_args()
    serve(args.asset, args.cert, args.key)
