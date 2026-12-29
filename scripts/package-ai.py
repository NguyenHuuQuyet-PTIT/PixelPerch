"""Build the portable x64 quota archive from a native Windows release build."""
import hashlib
import json
from pathlib import Path
import zipfile


ROOT = Path(__file__).resolve().parents[1]
FOLDER = "PixelPerch-AI/"
OUT = ROOT / "dist" / "PixelPerch-AI-Windows-x64.zip"
CONFIG = b'[general]\nlanguage = "vi"\nupdates = false\nstart_with_windows = false\n'
FILES = (
    "LICENSE", "PRIVACY.md", "res/brands/LICENSE.txt",
    "docs/AI-QUOTA.vi.md", "docs/pictures/ai-quota.png", "docs/pictures/ai-quota-details.png",
    "scripts/connect-quota.ps1", "scripts/connect-claude.ps1",
    "extensions/ai-quota/manifest.json", "extensions/ai-quota/README.md",
    "extensions/ai-quota/popup.html", "extensions/ai-quota/popup.css",
    "extensions/ai-quota/popup.mjs", "extensions/ai-quota/read.mjs",
)


def portable_exe():
    raw = (ROOT / "target/release/pixelperch.exe").read_bytes()
    pe = int.from_bytes(raw[60:64], "little")
    if raw[pe:pe + 6] != b"PE\0\0\x64\x86" or b"--claude-quota" not in raw:
        raise ValueError("Expected a Windows x64 build with quota support")
    # Same identity change as the portable target in release.ps1. Windows
    # otherwise treats the executable as the installer for notifications.
    setup = b'packageName="PixelPerch.SetupApp"'
    app = b'packageName="PixelPerch.Personal"'
    if raw.count(setup) != 1 or len(setup) != len(app):
        raise ValueError("Unexpected executable identity")
    return raw.replace(setup, app)


def main():
    exe = portable_exe()
    # Package only the listed files. No data, profile, host registration,
    # browser state, test fixtures or build-machine paths are copied.
    files = {name: (ROOT / name).read_bytes() for name in FILES}
    files["pixelperch.exe"] = exe
    files["data/config.toml"] = CONFIG
    files["README-VI.txt"] = ("Mở docs\\AI-QUOTA.vi.md để xem hướng dẫn kết nối Web và Claude Code.\r\n"
                              "Thoát bản cũ rồi chạy pixelperch.exe. Mở AI → Hạn mức AI.\r\n").encode("utf-8-sig")
    json.loads(files["extensions/ai-quota/manifest.json"])
    OUT.parent.mkdir(exist_ok=True)
    with zipfile.ZipFile(OUT, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as archive:
        for name, data in files.items():
            archive.writestr(FOLDER + name, data)
    with zipfile.ZipFile(OUT) as archive:
        if archive.testzip() or any(archive.read(FOLDER + key) != data for key, data in files.items()):
            raise ValueError("Archive verification failed")
    print(OUT, len(files), "files")
    print("SHA256", hashlib.sha256(OUT.read_bytes()).hexdigest())


if __name__ == "__main__":
    main()
