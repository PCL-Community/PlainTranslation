import http.cookiejar
import json
import time
import urllib.error
import urllib.parse
import urllib.request
import uuid

from e2e_support import BASE_URL, E2EFailure, require, set_mock_user


class Client:
    def __init__(self, label):
        self.label = label
        self.jar = http.cookiejar.CookieJar()
        self.opener = urllib.request.build_opener(
            urllib.request.HTTPCookieProcessor(self.jar)
        )
        self.csrf = None

    def _send(self, method, url, body=None, headers=None):
        data = None if body is None else json.dumps(body).encode("utf-8")
        request_headers = {"Accept": "application/json"}
        if data is not None:
            request_headers["Content-Type"] = "application/json"
        if headers:
            request_headers.update(headers)
        request = urllib.request.Request(url, data=data, headers=request_headers, method=method)
        try:
            response = self.opener.open(request, timeout=30)
            return response.status, response.read(), dict(response.headers)
        except urllib.error.HTTPError as err:
            return err.code, err.read(), dict(err.headers)

    def raw_api(self, method, path, body=None):
        headers = {}
        if method != "GET":
            require(self.csrf is not None, f"{self.label}: no CSRF token available")
            headers = {
                "Origin": BASE_URL,
                "X-CSRF-Token": self.csrf,
                "Idempotency-Key": str(uuid.uuid4()),
            }
        status, raw, headers_out = self._send(
            method, BASE_URL + path, body if method != "GET" else None, headers
        )
        try:
            parsed = json.loads(raw.decode("utf-8")) if raw else {}
        except Exception:
            parsed = {"raw": raw.decode("utf-8", errors="replace")[:300]}
        return status, parsed, headers_out

    def api(self, method, path, body=None):
        status, parsed, _ = self.raw_api(method, path, body)
        if status < 200 or status >= 300:
            raise E2EFailure(
                f"{self.label}: {method} {path} -> HTTP {status}: "
                f"{parsed.get('error', parsed)}"
            )
        return parsed.get("data")

    def expect_error(self, method, path, body, status, code=None):
        got_status, parsed, _ = self.raw_api(method, path, body)
        require(
            got_status == status,
            f"{self.label}: {method} {path} expected HTTP {status}, got {got_status}: {parsed}",
        )
        if code is not None:
            actual = parsed.get("error", {}).get("code")
            require(
                actual == code,
                f"{self.label}: {method} {path} expected error code {code}, got {actual}",
            )

    def get_html(self, path):
        status, raw, headers = self._send("GET", BASE_URL + path)
        return status, raw.decode("utf-8", errors="replace"), headers

    def login(self, login):
        set_mock_user(login)
        self.jar.clear()
        start_url = f"{BASE_URL}/auth/github/start?return_to=%2Fprojects"
        try:
            response = self.opener.open(start_url, timeout=45)
            status = response.status
            final_url = response.geturl()
            html = response.read().decode("utf-8", errors="replace")
        except urllib.error.HTTPError as err:
            body = err.read().decode("utf-8", errors="replace")[:300]
            raise E2EFailure(
                f"login flow for {login} returned HTTP {err.code} at {err.geturl()}: {body}"
            )
        require(
            status == 200 and urllib.parse.urlparse(final_url).path == "/projects",
            f"login flow for {login} ended at {final_url} (HTTP {status}); first bytes: {html[:200]}",
        )
        session = self.api("GET", "/api/v1/session")
        require(
            session["user"]["githubLogin"] == login,
            f"logged in as unexpected user: {session['user']}",
        )
        require(bool(session.get("csrfToken")), "session response has no CSRF token")
        self.csrf = session["csrfToken"]
        return session

    def poll_sync(self, component_id, run_id, timeout=150):
        deadline = time.time() + timeout
        last = None
        while time.time() < deadline:
            runs = self.api("GET", f"/api/v1/components/{component_id}/sync-runs")["syncRuns"]
            run = next((item for item in runs if item["id"] == run_id), None)
            if run and run["status"] in ("succeeded", "failed", "conflict"):
                return run
            last = run
            time.sleep(1)
        raise E2EFailure(f"sync run {run_id} did not finish in time; last={last}")

    def trigger_sync(self, component_id, timeout=150):
        started = self.api("POST", f"/api/v1/components/{component_id}/sync", {})
        return self.poll_sync(component_id, started["runId"], timeout=timeout)

    def unit_detail(self, unit_id, locale="zh-CN"):
        return self.api(
            "GET", f"/api/v1/units/{unit_id}?targetLocale={urllib.parse.quote(locale)}"
        )

    def wait_detail(self, unit_id, predicate, label, timeout=180):
        deadline = time.time() + timeout
        last = None
        while time.time() < deadline:
            last = self.unit_detail(unit_id)
            if predicate(last):
                return last
            time.sleep(1)
        raise E2EFailure(
            f"{label}: timed out; last status={last.get('status') if last else None}"
        )
