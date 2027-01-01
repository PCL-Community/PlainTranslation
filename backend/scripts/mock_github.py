#!/usr/bin/env python3
"""Local mock of the small GitHub OAuth/API surface used by PlainTranslation.

Test-only helper: run it separately and point PT_GITHUB_OAUTH_BASE and
PT_GITHUB_API_BASE at it. Never expose it on a public network.
"""
import json
import os
import sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import parse_qs, urlencode, urlparse

PORT = int(os.environ.get("MOCK_GITHUB_PORT", "18080"))
USER_FILE = os.environ.get("MOCK_GITHUB_USER_FILE", "")
OVERRIDE_LOGIN = None

USERS = {
    "mock-admin": {
        "id": 1001,
        "login": "mock-admin",
        "name": "Mock Admin",
        "created_at": "2020-01-01T00:00:00Z",
        "email": "admin@example.com",
        "orgs": [{"id": 500, "login": "example-org"}],
        "teams": [
            {
                "id": 700,
                "slug": "translators",
                "organization": {"id": 500, "login": "example-org"},
            }
        ],
    },
    "mock-bob": {
        "id": 1002,
        "login": "mock-bob",
        "name": "Mock Bob",
        "created_at": "2025-12-20T00:00:00Z",
        "email": "bob@example.org",
        "orgs": [],
        "teams": [],
    },
    "mock-carol": {
        "id": 1003,
        "login": "mock-carol",
        "name": "Mock Carol",
        "created_at": "2021-06-15T00:00:00Z",
        "email": "carol@sub.example.com",
        "orgs": [{"id": 500, "login": "example-org"}],
        "teams": [],
    },
}


def current_login():
    if OVERRIDE_LOGIN in USERS:
        return OVERRIDE_LOGIN
    if USER_FILE and Path(USER_FILE).exists():
        try:
            data = json.loads(Path(USER_FILE).read_text())
            login = data.get("login")
            if login in USERS:
                return login
        except Exception as exc:
            print(f"mock-github: bad user file: {exc}", file=sys.stderr, flush=True)
    return "mock-admin"


def login_from_token(kind, value):
    prefix = f"{kind}-"
    if value and value.startswith(prefix):
        login = value[len(prefix):]
        if login in USERS:
            return login
    return None


class Handler(BaseHTTPRequestHandler):
    server_version = "MockGitHub/1.0"

    def log_message(self, fmt, *args):
        path = urlparse(self.path).path
        print(f"mock-github: {self.command} {path}", flush=True)

    def send_json(self, status, payload):
        data = json.dumps(payload).encode("utf-8")
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def redirect(self, location):
        self.send_response(302)
        self.send_header("Location", location)
        self.end_headers()

    def bearer_login(self):
        auth = self.headers.get("Authorization", "")
        if not auth.startswith("Bearer "):
            return None
        return login_from_token("access", auth[len("Bearer "):].strip())

    def do_GET(self):
        parsed = urlparse(self.path)
        path = parsed.path
        query = parse_qs(parsed.query)

        if path == "/login/oauth/authorize":
            redirect_uri = (query.get("redirect_uri") or [""])[0]
            state = (query.get("state") or [""])[0]
            login = current_login()
            params = urlencode({"code": f"code-{login}", "state": state})
            sep = "&" if "?" in redirect_uri else "?"
            self.redirect(f"{redirect_uri}{sep}{params}")
            return

        login = self.bearer_login()
        if not login:
            self.send_json(401, {"message": "Bad credentials"})
            return
        user = USERS[login]

        if path == "/user":
            self.send_json(
                200,
                {
                    "id": user["id"],
                    "login": user["login"],
                    "name": user["name"],
                    "created_at": user["created_at"],
                },
            )
            return

        if path == "/user/emails":
            self.send_json(
                200,
                [
                    {
                        "email": user["email"],
                        "primary": True,
                        "verified": True,
                        "visibility": "private",
                    }
                ],
            )
            return

        if path == "/user/orgs":
            page = int((query.get("page") or ["1"])[0])
            self.send_json(200, user["orgs"] if page == 1 else [])
            return

        if path == "/user/teams":
            page = int((query.get("page") or ["1"])[0])
            self.send_json(200, user["teams"] if page == 1 else [])
            return

        self.send_json(404, {"message": "Not Found"})

    def do_POST(self):
        parsed = urlparse(self.path)
        if parsed.path == "/__mock/user":
            global OVERRIDE_LOGIN
            length = int(self.headers.get("Content-Length", "0"))
            try:
                payload = json.loads(self.rfile.read(length).decode("utf-8"))
                login = payload.get("login")
            except Exception:
                login = None
            if login in USERS:
                OVERRIDE_LOGIN = login
                self.send_json(200, {"login": login})
            else:
                self.send_json(400, {"error": "unknown mock user"})
            return
        if parsed.path != "/login/oauth/access_token":
            self.send_json(404, {"message": "Not Found"})
            return
        length = int(self.headers.get("Content-Length", "0"))
        form = parse_qs(self.rfile.read(length).decode("utf-8"))
        grant = (form.get("grant_type") or ["authorization_code"])[0]
        if grant == "refresh_token":
            login = login_from_token("refresh", (form.get("refresh_token") or [""])[0])
            if not login:
                self.send_json(200, {"error": "bad_refresh_token"})
                return
        else:
            login = login_from_token("code", (form.get("code") or [""])[0])
            verifier = (form.get("code_verifier") or [""])[0]
            if not login or len(verifier) < 43:
                self.send_json(200, {"error": "bad_verification_code"})
                return
        self.send_json(
            200,
            {
                "access_token": f"access-{login}",
                "token_type": "bearer",
                "scope": "read:user,user:email,read:org,offline_access",
                "expires_in": 28800,
                "refresh_token": f"refresh-{login}",
                "refresh_token_expires_in": 15897600,
            },
        )


if __name__ == "__main__":
    print(f"mock-github listening on 127.0.0.1:{PORT}", flush=True)
    host = os.environ.get("MOCK_GITHUB_HOST", "127.0.0.1")
    ThreadingHTTPServer((host, PORT), Handler).serve_forever()
