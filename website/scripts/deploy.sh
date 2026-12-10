#!/usr/bin/env bash
# Deploy the Ocelot website to Hostinger over FTPS.
#   website/scripts/deploy.sh              # build + upload + verify
#   website/scripts/deploy.sh --dry-run      # list what would be uploaded
#
# Credentials are read at run time from your FileZilla Site Manager entry
# (FILEZILLA_SITE, default "Hostinger") into a temporary 0600 netrc file.
set -euo pipefail
cd "$(dirname "$0")/.."

FILEZILLA_SITE="${FILEZILLA_SITE:-Hostinger}"
REMOTE_DIR="${REMOTE_DIR:-domains/ocelot-ide.com/public_html}"
OUT="."
DRY_RUN=0; [[ "${1:-}" == "--dry-run" ]] && DRY_RUN=1

NETRC=$(mktemp); trap 'rm -f "$NETRC"' EXIT; chmod 600 "$NETRC"
HOST=$(python3 - "$NETRC" "$FILEZILLA_SITE" <<'PYEOF'
import base64, sys, xml.etree.ElementTree as ET
from pathlib import Path
root = ET.parse(Path.home() / ".config/filezilla/sitemanager.xml").getroot()
site = next((s for s in root.iter("Server") if (s.findtext("Name") or "").strip() == sys.argv[2]), None)
if site is None:
    sys.exit(f"no FileZilla site named {sys.argv[2]!r}")
pw = site.find("Pass")
if pw is None or pw.get("encoding") != "base64":
    sys.exit("FileZilla password not stored (or protected by a master password)")
Path(sys.argv[1]).write_text(f"machine {site.findtext('Host')} login {site.findtext('User')} "
                             f"password {base64.b64decode(pw.text).decode()}\n")
print(site.findtext("Host"))
PYEOF
)

CURL=(curl -sS -k --ssl-reqd --netrc-file "$NETRC" --ftp-create-dirs --retry 2 -m 180)
upload() {
  local file="$1" rel="${1#./}"
  if (( DRY_RUN )); then echo "would upload $rel"; else "${CURL[@]}" -T "$file" "ftp://$HOST/$REMOTE_DIR/$rel"; fi
}

count=0
# Upload non-html assets first, then html pages, then .htaccess
while IFS= read -r -d '' f; do upload "$f"; count=$((count + 1)); done \
  < <(find "$OUT" -type f ! -name '*.html' ! -name '.htaccess' -print0)
while IFS= read -r -d '' f; do upload "$f"; count=$((count + 1)); done \
  < <(find "$OUT" -type f -name '*.html' -print0)
upload "$OUT/.htaccess"; count=$((count + 1))
(( DRY_RUN )) && { echo "dry run: $count file(s)"; exit 0; }

echo "uploaded $count file(s) to $REMOTE_DIR"
