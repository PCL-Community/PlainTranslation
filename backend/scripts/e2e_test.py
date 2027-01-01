#!/usr/bin/env python3
"""Container-only end-to-end test for PlainTranslation.

Run through deploy/compose.yaml + deploy/compose.e2e.yaml. It talks to the
public Caddy endpoint through the internal Compose network, drives the real
OAuth/API/web/sync/parser stack and verifies commits in a fixture bare Git repo.
"""
import sys
import uuid

from e2e_client import Client
from e2e_fixture import GitFixture
from e2e_support import BASE_URL, E2EFailure, psql, require, step, wait_ready
from e2e_web_checks import check_static_shell, find_js_asset, header_value


def main():
    wait_ready()
    fixture = GitFixture()
    fixture.prepare()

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
    run = admin.trigger_sync(component_id)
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

    greeting = bob.unit_detail(greeting_id)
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
    eligible = bob.unit_detail(greeting_id)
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
    voted = admin.unit_detail(greeting_id)
    require(voted["round"]["participants"] == 1, "participant count should be 1")
    require(voted["round"]["suggestions"][0]["voteCount"] == 1, "vote count should be 1")
    require(voted["round"]["myVoteSuggestionId"] == suggestion_id, "admin vote not recorded")
    psql(
        "UPDATE rounds SET closes_at = now() - interval '1 second', "
        "opened_at = now() - interval '2 hours' WHERE id = '"
        + round_id
        + "';"
    )
    finalized = admin.wait_detail(greeting_id,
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
    remote_target = fixture.show(target_file)
    require(zh_text in remote_target, "auto-exported target file lacks translated Greeting")
    require("Goodbye" in remote_target, "new target file lost source fallback nodes")
    require("Translation-Sync-Id:" in fixture.log(), "commit message lacks reconciliation trailer")

    step("manual reviewer finalization on second unit updates existing target file")
    multiline_text = "第一行\n第二行"
    b_suggestion = bob.api("POST", f"/api/v1/units/{multiline_id}/suggestions", {"targetLocale": "zh-CN", "text": multiline_text})
    b_round = b_suggestion["roundId"]
    b_sid = b_suggestion["suggestionId"]
    before_manual_commits = fixture.commit_count()
    manual = admin.api("POST", f"/api/v1/rounds/{b_round}/finalize", {"suggestionId": b_sid})
    require(manual.get("finalizationId"), "manual finalize response missing finalizationId")
    manual_detail = admin.wait_detail(multiline_id,
        lambda d: d["final"] is not None
        and d["final"]["method"] == "manual"
        and d["status"] == "in_sync"
        and d["repo"]["text"] == multiline_text,
        "manual finalization + export",
    )
    require(manual_detail["final"]["text"] == multiline_text, "manual final text mismatch")
    require(fixture.commit_count() == before_manual_commits + 1, "manual finalize should create exactly one new commit")
    remote_target = fixture.show(target_file)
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
    fixture.clone_external()
    external_file = fixture.external / target_file
    external_content = external_file.read_text(encoding="utf-8")
    require(zh_text in external_content, "cloned target file lacks expected translation")
    external_file.write_text(external_content.replace(zh_text, "外部修改（手工）"), encoding="utf-8")
    fixture.run(["add", "."], cwd=fixture.external)
    fixture.run(["commit", "--quiet", "-m", "external: manual translation change"], cwd=fixture.external)
    fixture.run(["push", "--quiet", "origin", "main"], cwd=fixture.external)
    fixture.chmod_remote()

    conflict_run = admin.trigger_sync(component_id)
    require(conflict_run["status"] == "conflict", f"external same-node change should be reported as conflict: {conflict_run}")
    conflict_detail = admin.unit_detail(greeting_id)
    require(conflict_detail["status"] == "conflict", "workspace did not surface conflict status")
    require(conflict_detail["final"] is not None and conflict_detail["final"]["text"] == zh_text, "existing finalization must be preserved during conflict")
    conflict = conflict_detail["conflict"]
    require(conflict is not None and conflict["resolvable"] is True and conflict["id"], "conflict should be resolvable with an id")
    require(conflict["observedText"] == "外部修改（手工）", "conflict did not capture external text")
    require("外部修改（手工）" in fixture.show(target_file), "sync must not overwrite external change automatically")

    resolve = admin.api("POST", f"/api/v1/conflicts/{conflict['id']}/resolve", {"resolution": "reapplyFinal"})
    require(resolve.get("finalizationId"), "conflict resolution response missing finalizationId")
    resolved_detail = admin.wait_detail(greeting_id,
        lambda d: d["status"] == "in_sync"
        and d["conflict"] is None
        and d["final"] is not None
        and d["final"]["text"] == zh_text,
        "reapply final after conflict",
    )
    require(resolved_detail["final"]["text"] == zh_text, "resolved final text changed")
    remote_target = fixture.show(target_file)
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