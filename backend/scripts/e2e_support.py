import json
import os
import subprocess
import time
import urllib.error
import urllib.request
from pathlib import Path

BASE_URL = os.environ.get("E2E_BASE_URL", "http://caddy:8088").rstrip("/")
MOCK_URL = os.environ.get("E2E_MOCK_URL", "http://mock-github:18080").rstrip("/")


class E2EFailure(AssertionError):
    pass


def require(condition, message):
    if not condition:
        raise E2EFailure(message)


def step(message):
    print(f"[e2e] {message}", flush=True)


def database_url():
    value = os.environ.get("DATABASE_URL", "").strip()
    if value:
        return value
    file_value = os.environ.get("DATABASE_URL_FILE", "").strip()
    require(bool(file_value), "DATABASE_URL or DATABASE_URL_FILE is required")
    return Path(file_value).read_text().strip()


def psql(sql):
    result = subprocess.run(
        ["psql", database_url(), "-v", "ON_ERROR_STOP=1", "-Atc", sql],
        env={**os.environ, "PGCONNECT_TIMEOUT": "10"},
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
    )
    if result.returncode != 0:
        raise E2EFailure(f"psql failed: {result.stderr.strip()}")
    return result.stdout.strip()


def http_json(method, url, payload=None, timeout=20):
    data = None if payload is None else json.dumps(payload).encode("utf-8")
    headers = {"Accept": "application/json"}
    if data is not None:
        headers["Content-Type"] = "application/json"
    request = urllib.request.Request(url, data=data, headers=headers, method=method)
    try:
        with urllib.request.urlopen(request, timeout=timeout) as response:
            body = response.read()
            return response.status, json.loads(body.decode("utf-8")) if body else {}
    except urllib.error.HTTPError as err:
        body = err.read()
        try:
            parsed = json.loads(body.decode("utf-8")) if body else {}
        except Exception:
            parsed = {"raw": body.decode("utf-8", errors="replace")[:300]}
        return err.code, parsed


def set_mock_user(login):
    status, body = http_json("POST", f"{MOCK_URL}/__mock/user", {"login": login}, timeout=10)
    require(status == 200, f"could not switch mock GitHub user to {login}: {status} {body}")


def wait_ready():
    step("waiting for Caddy and web")
    deadline = time.time() + 120
    last = "no response"
    while time.time() < deadline:
        try:
            status, body = http_json("GET", f"{BASE_URL}/api/v1/meta", timeout=5)
            if status == 200 and body.get("data", {}).get("authEnabled") is True:
                with urllib.request.urlopen(f"{BASE_URL}/login", timeout=10) as response:
                    html = response.read().decode("utf-8", errors="replace")
                    if response.status == 200 and "__nuxt" in html and "/_nuxt/" in html:
                        return
            last = f"meta={status} {body}"
        except Exception as exc:
            last = str(exc)
        time.sleep(1)
    raise E2EFailure(f"stack did not become ready: {last}")
