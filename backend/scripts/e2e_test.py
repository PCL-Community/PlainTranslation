#!/usr/bin/env python3
"""Container-only end-to-end test for PlainTranslation.

Run through deploy/compose.yaml + deploy/compose.e2e.yaml. It talks to the
public Caddy endpoint through the internal Compose network, drives the real
OAuth/API/web/sync/parser stack and verifies commits in a fixture bare Git repo.
"""
import base64
import hashlib
import http.cookiejar
import json
import os
import re
import shutil
import subprocess
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
import uuid
from pathlib import Path

BASE_URL = os.environ.get("E2E_BASE_URL", "http://caddy:8088").rstrip("/")
MOCK_URL = os.environ.get("E2E_MOCK_URL", "http://mock-github:18080").rstrip("/")
GIT_DIR = Path(os.environ.get("E2E_GIT_DIR", "/opt/pt/fixture"))
TIMEOUT = int(os.environ.get("E2E_TIMEOUT", "240"))

REMOTE = GIT_DIR / "remote.git"
TMP_ROOT = Path(os.environ.get("E2E_TMP_DIR", "/opt/pt/tmp"))
WORK = TMP_ROOT / "e2e-work"
EXTERNAL = TMP_ROOT / "e2e-external"

GIT_ENV = {
    key: value
    for key, value in os.environ.items()
    if not key.startswith("GIT_") and not key.startswith("GNUPG")
}
GIT_ENV.update(
    {
        "GIT_CONFIG_NOSYSTEM": "1",
        "GIT_CONFIG_GLOBAL": "/dev/null",
        "GIT_AUTHOR_NAME": "E2E Fixture",
        "GIT_AUTHOR_EMAIL": "fixture@example.invalid",
        "GIT_COMMITTER_NAME": "E2E Fixture",
        "GIT_COMMITTER_EMAIL": "fixture@example.invalid",
        "GIT_TERMINAL_PROMPT": "0",
        "LC_ALL": "C",
        "GIT_CONFIG_COUNT": "1",
        "GIT_CONFIG_KEY_0": "safe.directory",
        "GIT_CONFIG_VALUE_0": "*",
    }
)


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


def run_git(args, cwd=None):
    command = ["git", "-c", "safe.directory=*", "-c", "commit.gpgsign=false", "-c", "tag.gpgsign=false"] + args
    result = subprocess.run(
        command,
        cwd=str(cwd) if cwd else None,
        env=GIT_ENV,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
    )
    if result.returncode != 0:
        raise E2EFailure(f"git {' '.join(args[:3])} failed: {result.stderr.strip()}")
    return result.stdout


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


def chmod_remote():
    subprocess.run(["chmod", "-R", "a+rwX", str(REMOTE)], check=True)
    subprocess.run(["chown", "-R", "65534:65534", str(REMOTE)], check=True)


def chown_remote_root():
    subprocess.run(["chown", "-R", "0:0", str(REMOTE)], check=True)


def git_show(path):
    return run_git(["--git-dir", str(REMOTE), "show", f"refs/heads/main:{path}"])


def git_log():
    return run_git(["--git-dir", str(REMOTE), "log", "--format=%B", "refs/heads/main"])


def git_commit_count():
    return int(
        run_git(["--git-dir", str(REMOTE), "rev-list", "--count", "refs/heads/main"]).strip()
    )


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
        require(got_status == status, f"{self.label}: {method} {path} expected HTTP {status}, got {got_status}: {parsed}")
        if code is not None:
            actual = parsed.get("error", {}).get("code")
            require(actual == code, f"{self.label}: {method} {path} expected error code {code}, got {actual}")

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
            raise E2EFailure(f"login flow for {login} returned HTTP {err.code} at {err.geturl()}: {body}")
        require(
            status == 200 and urllib.parse.urlparse(final_url).path == "/projects",
            f"login flow for {login} ended at {final_url} (HTTP {status}); first bytes: {html[:200]}",
        )
        session = self.api("GET", "/api/v1/session")
        require(session["user"]["githubLogin"] == login, f"logged in as unexpected user: {session['user']}")
        require(bool(session.get("csrfToken")), "session response has no CSRF token")
        self.csrf = session["csrfToken"]
        return session


def poll_run(client, component_id, run_id, timeout=150):
    deadline = time.time() + timeout
    last = None
    while time.time() < deadline:
        runs = client.api("GET", f"/api/v1/components/{component_id}/sync-runs")["syncRuns"]
        run = next((item for item in runs if item["id"] == run_id), None)
        if run and run["status"] in ("succeeded", "failed", "conflict"):
            return run
        last = run
        time.sleep(1)
    raise E2EFailure(f"sync run {run_id} did not finish in time; last={last}")


def trigger_and_wait(client, component_id, timeout=150):
    started = client.api("POST", f"/api/v1/components/{component_id}/sync", {})
    run = poll_run(client, component_id, started["runId"], timeout=timeout)
    return run


def detail(client, unit_id, locale="zh-CN"):
    return client.api(
        "GET", f"/api/v1/units/{unit_id}?targetLocale={urllib.parse.quote(locale)}"
    )


def wait_detail(client, unit_id, predicate, label, timeout=180):
    deadline = time.time() + timeout
    last = None
    while time.time() < deadline:
        last = detail(client, unit_id)
        if predicate(last):
            return last
        time.sleep(1)
    raise E2EFailure(f"{label}: timed out; last status={last.get('status') if last else None}")


def prepare_fixture():
    step("preparing fixture Git repository")
    if GIT_DIR.exists():
        for child in GIT_DIR.iterdir():
            if child.name == "remote.git":
                shutil.rmtree(child)
            elif child.is_dir():
                shutil.rmtree(child)
    GIT_DIR.mkdir(parents=True, exist_ok=True)
    for temp in (WORK, EXTERNAL):
        if temp.exists():
            shutil.rmtree(temp)
    run_git(["init", "--bare", "--quiet", str(REMOTE)])
    (WORK / "Resources").mkdir(parents=True)
    source = (
        '<ResourceDictionary xmlns="https://github.com/avaloniaui"\n'
        '                    xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml">\n'
        '    <x:String x:Key="Greeting">Hello &amp; welcome</x:String>\n'
        '    <x:String x:Key="Multiline" xml:space="preserve">Goodbye\nSee you soon</x:String>\n'
        '    <x:String x:Key="Complex">Hello <Run>world</Run></x:String>\n'
        "</ResourceDictionary>\n"
    )
    (WORK / "Resources" / "Strings.en.xaml").write_text(source, encoding="utf-8")
    run_git(["init", "--quiet", "-b", "main"], cwd=WORK)
    run_git(["add", "."], cwd=WORK)
    run_git(["commit", "--quiet", "-m", "fixture: initial source dictionary"], cwd=WORK)
    run_git(["remote", "add", "origin", str(REMOTE)], cwd=WORK)
    run_git(["push", "--quiet", "-u", "origin", "main"], cwd=WORK)
    run_git(["--git-dir", str(REMOTE), "symbolic-ref", "HEAD", "refs/heads/main"])
    chmod_remote()


def header_value(headers, name):
    for key, value in headers.items():
        if key.lower() == name.lower():
            return value
    return None


def check_inline_scripts(html, csp, path):
    for match in re.finditer(r"<script\b([^>]*)>(.*?)</script>", html, flags=re.IGNORECASE | re.DOTALL):
        attrs = match.group(1)
        if re.search(r"\bsrc\s*=", attrs, flags=re.IGNORECASE):
            continue
        if re.search(r"\btype\s*=\s*[\"']application/(json|ld\+json)[\"']", attrs, flags=re.IGNORECASE):
            continue
        digest = base64.b64encode(hashlib.sha256(match.group(2).encode("utf-8")).digest()).decode("ascii")
        token = f"'sha256-{digest}'"
        require(token in csp, f"GET {path} inline script is not allowed by CSP hash ({token})")


def check_csp(headers, path):
    csp = header_value(headers, "Content-Security-Policy")
    require(csp is not None, f"{path} response has no Content-Security-Policy header")
    require("script-src 'self'" in csp, f"{path} CSP does not restrict scripts to self: {csp}")
    require(
        "unsafe-inline" not in csp.split("script-src", 1)[1].split(";", 1)[0],
        f"{path} CSP allows unsafe-inline scripts",
    )
    return csp


def check_static_shell(client, path):
    status, html, headers = client.get_html(path)
    require(status == 200, f"static GET {path} returned HTTP {status}; first bytes: {html[:300]}")
    content_type = (header_value(headers, "Content-Type") or "").lower()
    require("text/html" in content_type, f"static GET {path} content type is not HTML: {content_type}")
    require("__nuxt" in html and "/_nuxt/" in html, f"GET {path} did not return a built SPA shell")
    csp = check_csp(headers, path)
    check_inline_scripts(html, csp, path)
    cache = (header_value(headers, "Cache-Control") or "").lower()
    require("no-cache" in cache, f"SPA shell {path} must not be cached: {cache!r}")
    return html, headers


def find_js_asset(html, path):
    match = re.search(r'(?:src|href)="(/_nuxt/[^"]+\.js(?:\?[^"]*)?)"', html)
    require(match is not None, f"SPA shell {path} has no built JS asset")
    return match.group(1)


def main():
    wait_ready()
    prepare_fixture()

    step("logging in as bootstrap admin via mock GitHub OAuth")
    admin = Client("admin")
    admin_session = admin.login("mock-admin")
    require(admin_session["platform"]["admin"] is True, "mock-admin should be bootstrap platform admin")

    step("creating project, component and explicit resource mapping")
    project = admin.api(
        "POST",
        "/api/v1/projects",
        {
            "name": "E2E Demo",
            "description": "Container-only end-to-end translation project",
            "visibility": "authenticated",
            "sourceLocale": "en-US",
            "referenceLocale": "zh-CN",
            "targetLocales": ["zh-CN", "ja-JP"],
            "finalizeMode": "vote",
            "voteMinVotes": 1,
            "voteMinParticipants": 1,
            "voteDurationHours": 1,
            "syncIntervalMinutes": 60,
        },
    )
    project_id = project["id"]
    require(project["targetLocales"] == ["zh-CN", "ja-JP"], f"unexpected target locales: {project['targetLocales']}")
    component = admin.api(
        "POST",
        f"/api/v1/projects/{project_id}/components",
        {
            "name": "App",
            "remoteUrl": "https://github.com/example/plaintranslation-e2e.git",
            "branch": "main",
            "syncEnabled": True,
        },
    )
    component_id = component["id"]
    original_remote_url = component["remoteUrl"]
    other_component = admin.api(
        "POST",
        f"/api/v1/projects/{project_id}/components",
        {
            "name": "Other",
            "remoteUrl": "https://github.com/example/plaintranslation-e2e-other.git",
            "branch": "main",
            "syncEnabled": False,
        },
    )
    admin.api(
        "POST",
        f"/api/v1/components/{component_id}/resource-groups",
        {
            "name": "Strings",
            "files": [
                {"locale": "en-US", "repoPath": "Resources/Strings.en.xaml"},
                {"locale": "zh-CN", "repoPath": "Resources/Strings.zh-CN.xaml"},
                {"locale": "ja-JP", "repoPath": "Resources/Strings.ja-JP.xaml"},
            ],
        },
    )

    step("creating glossary term and three announcement scopes")
    admin.api(
        "POST",
        f"/api/v1/projects/{project_id}/glossary",
        {
            "sourceTerm": "welcome",
            "caseSensitive": False,
            "doNotTranslate": False,
            "note": "问候语",
            "translations": [{"locale": "zh-CN", "translation": "欢迎"}],
        },
    )
    global_announcement = admin.api("POST", "/api/v1/announcements", {"title": "全站维护公告", "body": "本周六进行例行维护。", "pinned": True})
    admin.api("POST", f"/api/v1/projects/{project_id}/announcements", {"title": "项目公告", "body": "请先阅读术语表。", "pinned": False})
    admin.api("POST", f"/api/v1/components/{component_id}/announcements", {"title": "部件公告", "body": "Strings 资源组采用显式映射。", "pinned": False})

    step("first sync: fetch source ResourceDictionary")
    run = trigger_and_wait(admin, component_id)
    require(run["status"] == "succeeded", f"first sync failed: {run}")
    require(run["filesScanned"] >= 1, "first sync did not scan source file")

    units_res = admin.api("GET", f"/api/v1/components/{component_id}/units?targetLocale=zh-CN&status=all")
    items = units_res["items"]
    by_key = {item["key"]: item for item in items}
    require(set(by_key.keys()) == {"Greeting", "Multiline"}, f"unexpected extracted units: {list(by_key)}")
    greeting_id = by_key["Greeting"]["unitId"]
    multiline_id = by_key["Multiline"]["unitId"]
    require(by_key["Greeting"]["sourceText"] == "Hello & welcome", "Greeting source entity decoding failed")
    require(by_key["Multiline"]["sourceText"] == "Goodbye\nSee you soon", "multiline source decoding failed")
    require(by_key["Greeting"]["status"] == "untranslated", "Greeting should start untranslated")
    require(by_key["Greeting"]["referenceText"] is None, "reference file should be absent before translation")

    step("status counts and neighbor lookup return minimal scoped data")
    counts = admin.api(
        "GET",
        f"/api/v1/components/{component_id}/units/counts?targetLocale=zh-CN",
    )
    require(
        counts == {"counts": {"untranslated": 2}},
        f"initial counts should contain only non-zero statuses: {counts}",
    )
    search_counts = admin.api(
        "GET",
        f"/api/v1/components/{component_id}/units/counts?targetLocale=zh-CN&search=Greet",
    )
    require(
        search_counts == {"counts": {"untranslated": 1}},
        f"searched counts mismatch: {search_counts}",
    )
    empty_counts = admin.api(
        "GET",
        f"/api/v1/components/{component_id}/units/counts?targetLocale=zh-CN&search=does-not-exist",
    )
    require(empty_counts == {"counts": {}}, f"empty counts should be an empty map: {empty_counts}")
    next_unit = admin.api(
        "GET",
        f"/api/v1/components/{component_id}/units/{greeting_id}/neighbor?targetLocale=zh-CN&status=all&direction=next",
    )
    require(next_unit == {"unitId": multiline_id}, f"next neighbor mismatch: {next_unit}")
    prev_edge = admin.api(
        "GET",
        f"/api/v1/components/{component_id}/units/{greeting_id}/neighbor?targetLocale=zh-CN&status=all&direction=prev",
    )
    require(prev_edge == {"unitId": None}, f"first unit should have no previous neighbor: {prev_edge}")
    prev_unit = admin.api(
        "GET",
        f"/api/v1/components/{component_id}/units/{multiline_id}/neighbor?targetLocale=zh-CN&status=all&direction=prev",
    )
    require(prev_unit == {"unitId": greeting_id}, f"previous neighbor mismatch: {prev_unit}")
    last_edge = admin.api(
        "GET",
        f"/api/v1/components/{component_id}/units/{multiline_id}/neighbor?targetLocale=zh-CN&status=all&direction=next",
    )
    require(last_edge == {"unitId": None}, f"last unit should have no next neighbor: {last_edge}")
    searched_next = admin.api(
        "GET",
        f"/api/v1/components/{component_id}/units/{greeting_id}/neighbor?targetLocale=zh-CN&status=all&direction=next&search=Multi",
    )
    require(searched_next == {"unitId": multiline_id}, f"searched neighbor mismatch: {searched_next}")
    admin.expect_error(
        "GET",
        f"/api/v1/components/{component_id}/units/{greeting_id}/neighbor?targetLocale=zh-CN&status=all&direction=sideways",
        None,
        400,
    )
    admin.expect_error(
        "GET",
        f"/api/v1/components/{component_id}/units/{uuid.uuid4()}/neighbor?targetLocale=zh-CN&status=all&direction=next",
        None,
        404,
    )
    admin.expect_error(
        "GET",
        f"/api/v1/components/{other_component['id']}/units/{greeting_id}/neighbor?targetLocale=zh-CN&status=all&direction=next",
        None,
        404,
    )
    admin.expect_error(
        "GET",
        f"/api/v1/components/{component_id}/units/counts?targetLocale=fr-FR",
        None,
        422,
        "invalid_target_locale",
    )
    admin.expect_error(
        "GET",
        f"/api/v1/components/{component_id}/units/{greeting_id}/neighbor?targetLocale=fr-FR&status=all&direction=next",
        None,
        422,
        "invalid_target_locale",
    )
    admin.expect_error(
        "GET",
        f"/api/v1/components/{component_id}/units/counts?targetLocale=zh-CN&search={'x' * 201}",
        None,
        400,
    )

    step("second GitHub user joins, reads context, suggests and is blocked from self-voting")
    bob = Client("bob")
    bob_session = bob.login("mock-bob")
    require(bob_session["platform"]["admin"] is False and bob_session["platform"]["reviewer"] is False, "bob must start with base permissions")
    bob.expect_error(
        "DELETE",
        f"/api/v1/announcements/{global_announcement['id']}",
        {},
        403,
    )
    feed = bob.api("GET", "/api/v1/announcements")["announcements"]
    require(
        any(item["id"] == global_announcement["id"] for item in feed),
        "non-admin must not be able to archive global announcements",
    )
    bob_projects = bob.api("GET", "/api/v1/projects")["projects"]
    require(any(item["id"] == project_id for item in bob_projects), "bob cannot see authenticated project")

    greeting = detail(bob, greeting_id)
    require(greeting["reference"] is None, "absent reference file must not fabricate reference text")
    require(greeting["repo"] is None and greeting["final"] is None, "new unit should have no baseline or finalization")
    require(any(t["sourceTerm"] == "welcome" for t in greeting["glossary"]), "glossary term should match source text")
    term = next(t for t in greeting["glossary"] if t["sourceTerm"] == "welcome")
    require(any(t["locale"] == "zh-CN" and t["translation"] == "欢迎" for t in term["translations"]), "glossary zh-CN translation missing")
    announcement_titles = {a["title"] for a in greeting["announcements"]}
    require({"项目公告", "部件公告"}.issubset(announcement_titles), f"workspace announcements missing scoped notices: {announcement_titles}")

    zh_text = "你好，欢迎使用"
    suggestion = bob.api("POST", f"/api/v1/units/{greeting_id}/suggestions", {"targetLocale": "zh-CN", "text": zh_text})
    suggestion_id = suggestion["suggestionId"]
    round_id = suggestion["roundId"]
    eligible = detail(bob, greeting_id)
    require(eligible["status"] == "open", f"suggestion did not open round: {eligible['status']}")
    require(eligible["round"]["mode"] == "vote" and eligible["round"]["state"] == "open", "vote round not opened correctly")
    require(eligible["round"]["suggestions"][0]["canVote"] is False, "author must not be allowed to vote for own suggestion")
    bob.expect_error("PUT", f"/api/v1/rounds/{round_id}/vote", {"suggestionId": suggestion_id}, 422, "self_vote_not_allowed")

    step("counts and neighbors follow status changes and filtered scope")
    updated_counts = admin.api(
        "GET",
        f"/api/v1/components/{component_id}/units/counts?targetLocale=zh-CN",
    )
    require(
        updated_counts == {"counts": {"open": 1, "untranslated": 1}},
        f"counts did not reflect status change: {updated_counts}",
    )
    require("total" not in updated_counts, "counts payload must not include a total")
    greeting_counts = admin.api(
        "GET",
        f"/api/v1/components/{component_id}/units/counts?targetLocale=zh-CN&search=Greet",
    )
    require(
        greeting_counts == {"counts": {"open": 1}},
        f"searched counts should omit zero statuses: {greeting_counts}",
    )
    next_untranslated = admin.api(
        "GET",
        f"/api/v1/components/{component_id}/units/{greeting_id}/neighbor?targetLocale=zh-CN&status=untranslated&direction=next",
    )
    require(
        next_untranslated == {"unitId": multiline_id},
        f"neighbor search from out-of-filter unit mismatch: {next_untranslated}",
    )
    prev_open = admin.api(
        "GET",
        f"/api/v1/components/{component_id}/units/{multiline_id}/neighbor?targetLocale=zh-CN&status=open&direction=prev",
    )
    require(prev_open == {"unitId": greeting_id}, f"filtered previous neighbor mismatch: {prev_open}")
    prev_untranslated = admin.api(
        "GET",
        f"/api/v1/components/{component_id}/units/{multiline_id}/neighbor?targetLocale=zh-CN&status=untranslated&direction=prev",
    )
    require(
        prev_untranslated == {"unitId": None},
        f"neighbor should exclude units outside the status filter: {prev_untranslated}",
    )

    step("admin votes and deadline auto-finalization pushes to Git")
    admin.api("PUT", f"/api/v1/rounds/{round_id}/vote", {"suggestionId": suggestion_id})
    voted = detail(admin, greeting_id)
    require(voted["round"]["participants"] == 1, "participant count should be 1")
    require(voted["round"]["suggestions"][0]["voteCount"] == 1, "vote count should be 1")
    require(voted["round"]["myVoteSuggestionId"] == suggestion_id, "admin vote not recorded")
    psql(
        "UPDATE rounds SET closes_at = now() - interval '1 second', "
        "opened_at = now() - interval '2 hours' WHERE id = '"
        + round_id
        + "';"
    )
    finalized = wait_detail(
        admin,
        greeting_id,
        lambda d: d["final"] is not None
        and d["final"]["method"] == "vote"
        and d["status"] == "in_sync"
        and bool(d["final"]["pushedAt"]),
        "vote auto-finalization + export",
    )
    require(finalized["final"]["text"] == zh_text, "auto finalization chose wrong text")
    require(finalized["repo"]["text"] == zh_text, "repository baseline was not updated after push")
    require(finalized["unit"]["sourceStatus"] == "active", "unit unexpectedly orphaned")
    target_file = "Resources/Strings.zh-CN.xaml"
    remote_target = git_show(target_file)
    require(zh_text in remote_target, "auto-exported target file lacks translated Greeting")
    require("Goodbye" in remote_target, "new target file lost source fallback nodes")
    require("Translation-Sync-Id:" in git_log(), "commit message lacks reconciliation trailer")

    step("manual reviewer finalization on second unit updates existing target file")
    multiline_text = "第一行\n第二行"
    b_suggestion = bob.api("POST", f"/api/v1/units/{multiline_id}/suggestions", {"targetLocale": "zh-CN", "text": multiline_text})
    b_round = b_suggestion["roundId"]
    b_sid = b_suggestion["suggestionId"]
    before_manual_commits = git_commit_count()
    manual = admin.api("POST", f"/api/v1/rounds/{b_round}/finalize", {"suggestionId": b_sid})
    require(manual.get("finalizationId"), "manual finalize response missing finalizationId")
    manual_detail = wait_detail(
        admin,
        multiline_id,
        lambda d: d["final"] is not None
        and d["final"]["method"] == "manual"
        and d["status"] == "in_sync"
        and d["repo"]["text"] == multiline_text,
        "manual finalization + export",
    )
    require(manual_detail["final"]["text"] == multiline_text, "manual final text mismatch")
    require(git_commit_count() == before_manual_commits + 1, "manual finalize should create exactly one new commit")
    remote_target = git_show(target_file)
    require(zh_text in remote_target and "第一行" in remote_target and "第二行" in remote_target, "manual export did not preserve Greeting or add Multiline")
    require("Goodbye" not in remote_target, "source fallback for finalized Multiline should be replaced")

    step("static SPA shell, fallback, asset caching and CSP checks")
    shell_html = None
    for path in [
        "/projects",
        f"/projects/{project_id}",
        f"/projects/{project_id}/glossary",
        f"/projects/{project_id}/announcements",
        f"/projects/{project_id}/settings",
        f"/projects/{project_id}/components/{component_id}",
        f"/projects/{project_id}/components/{component_id}/translate?locale=zh-CN",
        "/announcements",
        "/admin",
    ]:
        html, _headers = check_static_shell(admin, path)
        if shell_html is None:
            shell_html = html
    anonymous = Client("anonymous")
    check_static_shell(anonymous, "/login")

    asset_path = find_js_asset(shell_html, "/projects")
    status, raw, asset_headers = admin._send("GET", BASE_URL + asset_path, headers={"Accept": "*/*"})
    require(status == 200 and len(raw) > 1000, f"static JS asset {asset_path} failed: HTTP {status}")
    asset_type = (header_value(asset_headers, "Content-Type") or "").lower()
    require("javascript" in asset_type, f"static asset content type is not JavaScript: {asset_type}")
    asset_cache = (header_value(asset_headers, "Cache-Control") or "").lower()
    require("immutable" in asset_cache and "max-age=31536000" in asset_cache, f"static asset cache header is wrong: {asset_cache!r}")

    status, parsed, _headers = anonymous.raw_api("GET", "/api/v1/projects")
    require(status == 401 and isinstance(parsed.get("error"), dict), f"/api/* must route to backend, got HTTP {status}: {parsed}")

    step("external repository edit creates conflict; reviewer reapplies platform text")
    chown_remote_root()
    run_git(["clone", "--quiet", "--branch", "main", str(REMOTE), str(EXTERNAL)])
    external_file = EXTERNAL / target_file
    external_content = external_file.read_text(encoding="utf-8")
    require(zh_text in external_content, "cloned target file lacks expected translation")
    external_file.write_text(external_content.replace(zh_text, "外部修改（手工）"), encoding="utf-8")
    run_git(["add", "."], cwd=EXTERNAL)
    run_git(["commit", "--quiet", "-m", "external: manual translation change"], cwd=EXTERNAL)
    run_git(["push", "--quiet", "origin", "main"], cwd=EXTERNAL)
    chmod_remote()

    conflict_run = trigger_and_wait(admin, component_id)
    require(conflict_run["status"] == "conflict", f"external same-node change should be reported as conflict: {conflict_run}")
    conflict_detail = detail(admin, greeting_id)
    require(conflict_detail["status"] == "conflict", "workspace did not surface conflict status")
    require(conflict_detail["final"] is not None and conflict_detail["final"]["text"] == zh_text, "existing finalization must be preserved during conflict")
    conflict = conflict_detail["conflict"]
    require(conflict is not None and conflict["resolvable"] is True and conflict["id"], "conflict should be resolvable with an id")
    require(conflict["observedText"] == "外部修改（手工）", "conflict did not capture external text")
    require("外部修改（手工）" in git_show(target_file), "sync must not overwrite external change automatically")

    resolve = admin.api("POST", f"/api/v1/conflicts/{conflict['id']}/resolve", {"resolution": "reapplyFinal"})
    require(resolve.get("finalizationId"), "conflict resolution response missing finalizationId")
    resolved_detail = wait_detail(
        admin,
        greeting_id,
        lambda d: d["status"] == "in_sync"
        and d["conflict"] is None
        and d["final"] is not None
        and d["final"]["text"] == zh_text,
        "reapply final after conflict",
    )
    require(resolved_detail["final"]["text"] == zh_text, "resolved final text changed")
    remote_target = git_show(target_file)
    require(zh_text in remote_target and "外部修改（手工）" not in remote_target, "reapply did not restore platform text")
    require(len(resolved_detail["history"]) >= 2, "reapply should keep finalization history")
    require(resolved_detail["history"][0]["active"] is True and resolved_detail["history"][1]["active"] is False, "finalization history active flags are wrong")

    step("GitHub attribute rule grants and revokes platform reviewer permission")
    users_res = admin.api("GET", "/api/v1/admin/users")
    users = {item["githubLogin"]: item for item in users_res["users"]}
    require({"mock-admin", "mock-bob"}.issubset(users.keys()), "admin users endpoint missing logged-in users")
    admin.api(
        "POST",
        "/api/v1/admin/rules",
        {
            "scope": "platform",
            "role": "platform_reviewer",
            "conditions": [
                {"type": "account_age_days", "minDays": 180},
                {"type": "email_domain", "domain": "example.com", "includeSubdomains": True},
                {"type": "github_org", "orgId": 500},
            ],
        },
    )
    rules = admin.api("GET", "/api/v1/admin/rules")["rules"]
    platform_rule = next((r for r in rules if r["scope"] == "platform" and r["enabled"]), None)
    require(platform_rule is not None, "platform rule was not created")
    carol = Client("carol")
    carol.login("mock-carol")
    carol_session = carol.api("GET", "/api/v1/session")
    require(carol_session["platform"]["reviewer"] is True, "carol should match all rule conditions")
    require(carol_session["platform"]["admin"] is False, "rule must not grant platform admin")
    bob_session = bob.api("GET", "/api/v1/session")
    require(bob_session["platform"]["reviewer"] is False, "bob should not match the rule")
    admin.api("PATCH", f"/api/v1/rules/{platform_rule['id']}", {"enabled": False})
    carol_session = carol.api("GET", "/api/v1/session")
    require(carol_session["platform"]["reviewer"] is False, "disabling rule should revoke reviewer immediately")

    step("restricted visibility and manual project grant/revoke")
    admin.api("PATCH", f"/api/v1/projects/{project_id}", {"visibility": "restricted"})
    bob_projects = bob.api("GET", "/api/v1/projects")["projects"]
    require(all(item["id"] != project_id for item in bob_projects), "restricted project leaked to ungranted user")
    bob.expect_error("GET", f"/api/v1/projects/{project_id}", None, 404)
    bob_user_id = users["mock-bob"]["id"]
    grant = admin.api(
        "POST",
        "/api/v1/admin/grants",
        {"userId": bob_user_id, "scope": "project", "projectId": project_id, "role": "member"},
    )
    require(bob.api("GET", f"/api/v1/projects/{project_id}")["id"] == project_id, "manual grant did not restore restricted access")
    admin.api("POST", f"/api/v1/grants/{grant['id']}/revoke", {})
    bob.expect_error("GET", f"/api/v1/projects/{project_id}", None, 404)
    bob.expect_error(
        "GET",
        f"/api/v1/components/{component_id}/units/counts?targetLocale=zh-CN",
        None,
        404,
    )
    bob.expect_error(
        "GET",
        f"/api/v1/components/{component_id}/units/{greeting_id}/neighbor?targetLocale=zh-CN&status=all&direction=next",
        None,
        404,
    )

    step("HTTPS credential is cleared when the remote repository changes")
    stored_credential = admin.api(
        "PUT",
        f"/api/v1/components/{component_id}/credential",
        {"type": "httpsToken", "username": "x-access-token", "token": "e2e-credential-token"},
    )
    require(
        stored_credential["credential"]["type"] == "httpsToken",
        "HTTPS credential was not stored",
    )
    changed = admin.api(
        "PATCH",
        f"/api/v1/components/{component_id}",
        {"remoteUrl": "https://github.com/example/plaintranslation-e2e-path-change.git"},
    )
    require(
        changed["credential"] is None,
        "credential must be cleared when the repository path changes",
    )
    admin.api(
        "PATCH",
        f"/api/v1/components/{component_id}",
        {"remoteUrl": original_remote_url},
    )
    stored_credential = admin.api(
        "PUT",
        f"/api/v1/components/{component_id}/credential",
        {"type": "httpsToken", "username": "x-access-token", "token": "e2e-credential-token"},
    )
    require(
        stored_credential["credential"]["type"] == "httpsToken",
        "HTTPS credential was not stored",
    )
    changed = admin.api(
        "PATCH",
        f"/api/v1/components/{component_id}",
        {"remoteUrl": "https://gitlab.com/example/plaintranslation-e2e.git"},
    )
    require(
        changed["credential"] is None,
        "credential must be cleared when the remote host changes",
    )
    admin.api(
        "PATCH",
        f"/api/v1/components/{component_id}",
        {"remoteUrl": original_remote_url},
    )

    step("all end-to-end checks passed")
    print("E2E OK", flush=True)
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except E2EFailure as exc:
        print(f"E2E FAILED: {exc}", file=sys.stderr, flush=True)
        sys.exit(1)
    except Exception as exc:
        print(f"E2E ERROR: {type(exc).__name__}: {exc}", file=sys.stderr, flush=True)
        sys.exit(2)
