"""Build-time packaging only. Run at project root, Python 3.11+."""
import hashlib
import json
import os
from pathlib import Path
import struct
import tomllib
import zipfile

manifest = json.loads(Path("plugin.json").read_text("utf-8"))
project = tomllib.loads(Path("Cargo.toml").read_text("utf-8"))["package"]
assert manifest["id"] == "yandex-maps"
assert manifest["main"] == manifest["name"] == project["name"] != ""
assert manifest["kind"] == "rust" and manifest["api"] == 1
assert manifest["version"] == project["version"]
assert manifest["provides"] == ["tools", "commands"]
assert manifest["category"] == "info" and manifest["icon"] == "icon.svg"
icon = Path("icon.svg").read_bytes()
assert 0 < len(icon) <= 16 * 1024
assert b"<script" not in icon.lower() and b"onload" not in icon.lower()

root = Path(os.getenv("CARGO_TARGET_DIR", "target"))
checksums = []
for arch, target, bits, machine in [
    ("arm64", "aarch64-unknown-linux-musl", 2, 183),
    ("armv7", "armv7-unknown-linux-musleabihf", 1, 40),
]:
    exe_path = root / target / "release" / manifest["main"]
    exe = exe_path.read_bytes()
    assert exe[:6] == b"\x7fELF" + bytes([bits, 1])
    assert struct.unpack_from("<H", exe, 18)[0] == machine
    offset = struct.unpack_from("<Q" if bits == 2 else "<I", exe, 32 if bits == 2 else 28)[0]
    size, count = struct.unpack_from("<HH", exe, 54 if bits == 2 else 42)
    assert count and size
    headers = [struct.unpack_from("<I", exe, offset + i * size)[0] for i in range(count)]
    assert 1 in headers and 3 not in headers, "missing loadable segment or dynamic loader"
    metadata = dict(manifest, arch=arch)
    data = (json.dumps(metadata, ensure_ascii=False, indent=2) + "\n").encode("utf-8")
    assert len(data) <= 256 * 1024 and len(data) + len(exe) + len(icon) <= 48 * 1024**2
    name = f"jarvis-plugin-{arch}.zip"
    with zipfile.ZipFile(name, "w") as archive:
        for entry_name, content, mode in [
            ("plugin.json", data, 0o100644),
            ("icon.svg", icon, 0o100644),
            (metadata["main"], exe, 0o100700),
        ]:
            entry = zipfile.ZipInfo(entry_name, (2026, 1, 1, 0, 0, 0))
            entry.create_system = 3
            entry.external_attr = mode << 16
            archive.writestr(entry, content, compress_type=zipfile.ZIP_DEFLATED, compresslevel=9)
    with zipfile.ZipFile(name) as archive:
        assert sorted(archive.namelist()) == sorted(["plugin.json", "icon.svg", metadata["main"]])
        assert archive.testzip() is None and archive.read(metadata["main"]) == exe
        assert json.loads(archive.read("plugin.json")) == metadata
    assert Path(name).stat().st_size <= 24 * 1024**2
    checksums.append(f"{hashlib.sha256(Path(name).read_bytes()).hexdigest()}  {name}\n")
    print(f"{arch} ELF verified, {len(exe)} bytes. {name} {Path(name).stat().st_size} bytes.")
Path("SHA256SUMS.txt").write_bytes("".join(checksums).encode("ascii"))
