"""Package the matching x64 or ARM64 setup binary as a portable archive."""
import argparse
import hashlib
import json
from pathlib import Path
import zipfile


ROOT = Path(__file__).resolve().parents[1]
FOLDER = "PixelPerch-AI/"
CONFIG = b'theme = "mist"\n\n[general]\nlanguage = "vi"\nupdates = false\nstart_with_windows = false\n'
FILES = (
    "LICENSE", "PRIVACY.md", "res/brands/LICENSE.txt",
    "docs/AI-QUOTA.vi.md", "docs/pictures/ai-quota.png", "docs/pictures/ai-quota-details.png",
    "docs/pictures/ai-quota-bars.png", "docs/pictures/ai-quota-night.png", "docs/pictures/ai-themes.png",
    "docs/pictures/ai-quota-both.png", "docs/pictures/ai-sync-browser.png",
    "docs/pictures/ai-sync-sources.png", "docs/pictures/ai-extension.png",
    "docs/pictures/ai-themes-dark.png", "docs/pictures/ai-sync-connected.png",
    "docs/CONNECT-AI.html",
    "scripts/connect-quota.ps1", "scripts/connect-claude.ps1",
    "extensions/ai-quota/manifest.json", "extensions/ai-quota/README.md",
    "extensions/ai-quota/popup.html", "extensions/ai-quota/popup.css",
    "extensions/ai-quota/popup.mjs", "extensions/ai-quota/read.mjs",
    "extensions/ai-quota/sync.mjs", "extensions/ai-quota/worker.mjs",
    "extensions/ai-quota/usage.html", "extensions/ai-quota/usage.mjs",
)


def portable_exe(path, arch):
    raw = path.read_bytes()
    pe = int.from_bytes(raw[60:64], "little")
    machine = {"x64": b"\x64\x86", "arm64": b"\x64\xaa"}[arch]
    if raw[pe:pe + 6] != b"PE\0\0" + machine or b"--claude-quota" not in raw:
        raise ValueError(f"Expected a Windows {arch} build with quota support")
    # Same identity change as the portable target in release.ps1. Windows
    # otherwise treats the executable as the installer for notifications.
    setup = b'packageName="PixelPerch.SetupApp"'
    app = b'packageName="PixelPerch.Personal"'
    if raw.count(setup) != 1 or len(setup) != len(app):
        raise ValueError("Unexpected executable identity")
    return raw.replace(setup, app)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--arch", choices=("x64", "arm64"), default="x64")
    parser.add_argument("--exe", type=Path, default=ROOT / "target/release/pixelperch.exe")
    args = parser.parse_args()
    exe = portable_exe(args.exe, args.arch)
    OUT = ROOT / "dist" / f"PixelPerch-portable-{args.arch}.zip"
    # Package only the listed files. No data, profile, host registration,
    # browser state, test fixtures or build-machine paths are copied.
    files = {name: (ROOT / name).read_bytes() for name in FILES}
    files["pixelperch.exe"] = exe
    files["data/config.toml"] = CONFIG
    files["README-VI.txt"] = ("Thoát bản cũ rồi chạy pixelperch.exe. Mở AI → Hạn mức AI.\r\n"
                              "Trong Cài đặt → Giao diện, chọn chủ đề, màu và kiểu hiển thị hạn mức.\r\n"
                              "App và Web tự đồng bộ. Chọn Cả hai để xem phần trăm còn lại và giờ đặt lại từng kỳ 5 giờ và 7 ngày.\r\n"
                              "Thiết lập tự động một lần ở Web → một dịch vụ → Kết nối và mở hướng dẫn.\r\n"
                              "Tải thư mục extensions\\ai-quota vào Chrome, Edge hoặc Brave. Đăng nhập, bật các dịch vụ và cấp quyền. Nếu vừa chuyển kết nối, tải tiện ích từ thư mục mới.\r\n"
                              "Giữ trình duyệt mở. Mở docs\\AI-QUOTA.vi.md để xem cách đồng bộ tự động hoặc kết nối một tài khoản riêng.\r\n"
                              "Bản mới nhất https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest\r\n").encode("utf-8-sig")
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
