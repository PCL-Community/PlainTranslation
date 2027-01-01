import base64
import hashlib
import re

from e2e_support import require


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
