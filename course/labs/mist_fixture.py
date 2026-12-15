"""Local HTTP peer for the Mist SDK course. Run with Python 3.9+."""

import argparse
import json
import secrets
import time
from http import HTTPStatus
from http.cookies import SimpleCookie
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path
from urllib.parse import parse_qs, urlsplit


ORG = "00000000-0000-4000-8000-000000000010"
SITES = json.loads(Path(__file__).with_name("sites.json").read_text())
TOKEN = "workshop-token"


class FixtureServer(HTTPServer):
    def __init__(self, address, scenario):
        super().__init__(address, Handler)
        self.scenario = scenario
        self.sessions = {}
        self.throttled = False


class Handler(BaseHTTPRequestHandler):
    def send_body(self, status, value, headers=()):
        body = json.dumps(value).encode()
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        for key, header_value in headers:
            self.send_header(key, header_value)
        self.end_headers()
        self.wfile.write(body)

    def session_id(self):
        cookies = SimpleCookie(self.headers.get("Cookie", ""))
        cookie = cookies.get("sessionid")
        return cookie.value if cookie else ""

    def session(self):
        session = self.server.sessions.get(self.session_id())
        if session and session["expires"] > time.monotonic():
            return session
        return None

    def do_GET(self):
        url = urlsplit(self.path)
        session = self.session()
        has_token = self.headers.get("Authorization") == f"Token {TOKEN}"
        if not (session or has_token):
            return self.send_body(401, {"detail": "credentials required"})
        if url.path == "/api/v1/self" and session:
            passed = session["passed"]
            return self.send_body(200, {
                "email": "learner@example.test",
                "two_factor_required": True,
                "two_factor_passed": passed,
                "privileges": [{"scope": "org", "org_id": ORG, "role": "read"}] if passed else [],
            })
        if url.path != f"/api/v1/orgs/{ORG}/sites" or not (has_token or session["passed"]):
            return self.send_body(403, {"detail": "outside fixture scope"})
        query = parse_qs(url.query)
        try:
            page = int(query.get("page", ["1"])[0])
            limit = int(query.get("limit", ["100"])[0])
            if page < 1 or limit < 0:
                raise ValueError
        except ValueError:
            return self.send_body(400, {"detail": "invalid page or limit"})
        if self.server.scenario == "fail-page-two" and page == 2:
            return self.send_body(503, {"detail": "page two unavailable"})
        if self.server.scenario == "throttle-once" and not self.server.throttled:
            self.server.throttled = True
            return self.send_body(429, {"detail": "try again"}, [("Retry-After", "1")])
        if self.server.scenario == "malformed":
            return self.send_body(200, [{"id": 19, "name": []}])
        start = (page - 1) * limit
        self.send_body(200, SITES[start:start + limit], [
            ("X-Page-Page", str(page)), ("X-Page-Limit", str(limit)), ("X-Page-Total", str(len(SITES))),
        ])

    def do_POST(self):
        try:
            body = json.loads(self.rfile.read(int(self.headers.get("Content-Length", 0))) or b"{}")
            if not isinstance(body, dict):
                raise ValueError
        except ValueError:
            return self.send_body(400, {"detail": "expected a JSON object"})
        if self.path == "/api/v1/login":
            if body.get("email") != "learner@example.test" or body.get("password") != "workshop-password":
                return self.send_body(401, {"detail": "invalid credentials"})
            sid, csrf = secrets.token_hex(12), secrets.token_hex(12)
            self.server.sessions[sid] = {"csrf": csrf, "passed": False, "expires": time.monotonic() + 120}
            return self.send_body(200, {"two_factor_required": True, "two_factor_passed": False}, [
                ("Set-Cookie", f"sessionid={sid}; Path=/; HttpOnly"),
                ("Set-Cookie", f"csrftoken={csrf}; Path=/"),
            ])
        session = self.session()
        if not session:
            return self.send_body(401, {"detail": "session missing or expired"})
        if self.headers.get("X-CSRFToken") != session["csrf"]:
            return self.send_body(403, {"detail": "missing or invalid CSRF header"})
        if self.path == "/api/v1/login/two_factor":
            if body.get("two_factor") != "123456":
                return self.send_body(401, {"detail": "invalid code"})
            session["passed"] = True
            return self.send_body(200, {})
        if self.path == "/api/v1/logout":
            del self.server.sessions[self.session_id()]
            return self.send_body(200, {})
        self.send_body(HTTPStatus.NOT_FOUND, {"detail": "unknown workshop operation"})


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--port", type=int, default=8765)
    parser.add_argument("--scenario", choices=["ok", "fail-page-two", "throttle-once", "malformed"], default="ok")
    args = parser.parse_args()
    with FixtureServer(("127.0.0.1", args.port), args.scenario) as server:
        print(f"Workshop fixture on http://127.0.0.1:{server.server_port} ({args.scenario})", flush=True)
        try:
            server.serve_forever()
        except KeyboardInterrupt:
            pass
