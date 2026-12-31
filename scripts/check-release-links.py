"""Check tracked PixelPerch download links and an optional release payload offline."""
import argparse
from pathlib import Path
import re
import subprocess

ROOT = Path(__file__).resolve().parents[1]
REPO = "NguyenHuuQuyet-PTIT/PixelPerch"
LATEST = f"https://github.com/{REPO}/releases/latest"
DOWNLOAD = LATEST + "/download/"
INSTALLERS = {"PixelPerch-Setup.exe", "PixelPerch-Setup-arm64.exe"}
PORTABLE = {"PixelPerch-portable-x64.zip", "PixelPerch-portable-arm64.zip"}
OFFERS = {"update.json", "update-arm64.json"}
ASSETS = INSTALLERS | PORTABLE | OFFERS
ALLOWED = {LATEST, f"https://img.shields.io/github/v/release/{REPO}"} | {
    DOWNLOAD + asset for asset in ASSETS
}
LINK = re.compile(
    r"""(?:https?:)?//(?:(?:www\.)?github\.com/[\w.-]+/PixelPerch/(?:releases|archive)\b"""
    r"""|img\.shields\.io/github/v/release/[\w.-]+/PixelPerch\b"""
    r"""|apps\.microsoft\.com/(?:detail|store/detail)/(?:[\w.-]+/)?9P2959VB9726\b)[^\s\[\]<>"'`()\\]*""", re.I
)
# Relative Markdown links only work at specific GitHub paths. They break in
# a portable ZIP, in the installer help and when entries become release notes.
TARGET = re.compile(
    r"""(?:\]\(\s*<?|^\s*\[[^\]]+\]:\s*<?|\bhref\s*=\s*["'])([^\s<>"'`()\[\]]+)""", re.I
)
DOWNLOAD_FILE = re.compile(r"(?:^|/)PixelPerch[^/]*\.(?:exe|zip)(?:$|[?#])", re.I)


def check_links(name, text):
    urls = set()
    for line_number, line in enumerate(text.splitlines(), 1):
        for target in TARGET.findall(line):
            relative_release = "://" not in target and re.search(r"(?:^|/)releases(?:/|$)", target, re.I)
            if (relative_release or DOWNLOAD_FILE.search(target)) and target not in ALLOWED:
                raise SystemExit(f"{name}:{line_number}: use an absolute latest download link for {target}")
        for match in LINK.finditer(line):
            url = match.group().rstrip(".,;!")
            if url == DOWNLOAD and name == "src/update/mod.rs":
                continue  # The updater appends the filename for the host architecture.
            if url not in ALLOWED:
                raise SystemExit(f"{name}:{line_number}: unexpected release link {url}")
            urls.add(url)
    if name == "README.md":
        for asset in INSTALLERS | PORTABLE:
            if DOWNLOAD + asset not in urls:
                raise SystemExit(f"{name}: missing latest link for {asset}")
    if name == "scripts/package-ai.py" and LATEST not in urls:
        raise SystemExit(f"{name}: missing latest release link in the portable guide")
    if name == "scripts/release.ps1":
        if not any("release create" in line and f"--repo {REPO}" in line and "--latest" in line.split()
                   for line in text.splitlines() if not line.lstrip().startswith("#")):
            raise SystemExit(f"{name}: expected --latest for {REPO}")
    if name == "src/update/mod.rs":
        for value in {DOWNLOAD} | INSTALLERS | OFFERS:
            if f'"{value}"' not in text:
                raise SystemExit(f"{name}: missing updater value {value}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--notes", type=Path)
    parser.add_argument("--assets", type=Path, nargs="+")
    args = parser.parse_args()
    tracked = subprocess.check_output(["git", "ls-files", "-z"], cwd=ROOT)
    names = tracked.decode("utf-8").rstrip("\0").split("\0")
    for name in names:
        data = (ROOT / name).read_bytes()
        if b"\0" not in data:
            check_links(name, data.decode("utf-8"))
    if args.notes:
        check_links(str(args.notes), args.notes.read_text(encoding="utf-8-sig"))
    if args.assets:
        missing = ASSETS - {p.name for p in args.assets if p.is_file() and p.stat().st_size}
        if missing:
            raise SystemExit("Missing release assets: " + ", ".join(sorted(missing)))
    print(f"Checked release links in {len(names)} tracked files.")


if __name__ == "__main__":
    main()
