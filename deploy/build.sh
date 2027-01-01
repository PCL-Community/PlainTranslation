#!/usr/bin/env bash
set -euo pipefail

# Compile on the host with the global Rust (kache-aware) and pnpm toolchains.
# Container images only carry runtime artifacts from deploy/.build.
repo="$(cd "$(dirname "$0")/.." && pwd)"
cd "$repo"
export PATH="$HOME/.cargo/bin:$PATH"

pnpm_bin="${PNPM:-$HOME/.local/share/pnpm/bin/pnpm}"
if [ ! -x "$pnpm_bin" ]; then
  pnpm_bin="$(command -v pnpm)"
fi

(cd "$repo/backend" && cargo build --release --locked --bins)

target_dir="${CARGO_TARGET_DIR:-$repo/backend/target}"
if [[ "$target_dir" != /* ]]; then
  target_dir="$repo/backend/$target_dir"
fi

if [ ! -d "$repo/frontend/node_modules" ]; then
  (cd "$repo/frontend" && "$pnpm_bin" install --frozen-lockfile)
fi
(cd "$repo/frontend" && "$pnpm_bin" generate)

if [ ! -f "$repo/frontend/.output/public/index.html" ]; then
  echo "static frontend build did not produce .output/public/index.html" >&2
  exit 1
fi
if [ ! -f "$repo/frontend/.output/public/200.html" ]; then
  cp "$repo/frontend/.output/public/index.html" "$repo/frontend/.output/public/200.html"
fi
find "$repo/frontend/.output/public" -mindepth 1 -maxdepth 1 -type d ! -name '_nuxt' -exec rm -rf {} +

rm -rf "$repo/deploy/.build"
mkdir -p "$repo/deploy/.build/bin" "$repo/deploy/.build/frontend"
for bin in pt-web pt-sync pt-parser pt-migrate; do
  install -m 0755 "$target_dir/release/$bin" "$repo/deploy/.build/bin/$bin"
done
cp -a "$repo/frontend/.output/public/." "$repo/deploy/.build/frontend/"

python3 - "$repo/frontend/.output/public" "$repo/deploy/Caddyfile" "$repo/deploy/.build/Caddyfile" <<'PY'
import base64
import hashlib
import pathlib
import re
import sys

public = pathlib.Path(sys.argv[1])
caddy_src = pathlib.Path(sys.argv[2]).read_text(encoding="utf-8")
out = pathlib.Path(sys.argv[3])
placeholder = "PT_CSP_SCRIPT_HASHES_PLACEHOLDER"
if placeholder not in caddy_src:
    raise SystemExit(f"Caddyfile is missing {placeholder}")

tokens = set()
for html_path in public.rglob("*.html"):
    text = html_path.read_text(encoding="utf-8")
    for match in re.finditer(r"<script\b([^>]*)>(.*?)</script>", text, flags=re.IGNORECASE | re.DOTALL):
        attrs, content = match.group(1), match.group(2)
        if re.search(r"\bsrc\s*=", attrs, flags=re.IGNORECASE):
            continue
        if re.search(r"\btype\s*=\s*[\"']application/(?:json|ld\+json)[\"']", attrs, flags=re.IGNORECASE):
            continue
        digest = base64.b64encode(hashlib.sha256(content.encode("utf-8")).digest()).decode("ascii")
        tokens.add(f"'sha256-{digest}'")

out.write_text(caddy_src.replace(placeholder, " ".join(sorted(tokens))), encoding="utf-8")
print(f"Prepared CSP hashes for {len(tokens)} inline script(s)")
PY

echo "Prepared runtime artifacts in deploy/.build"
echo "Next: cd deploy && podman compose up -d --build (or docker compose)"
