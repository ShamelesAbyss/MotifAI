"""Create and integrity-check the Windows distribution payload."""
import hashlib
import json
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import tomllib
import zipfile

root = Path(__file__).resolve().parents[1]
release = Path(sys.argv[1]).resolve()
commit = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=root, text=True).strip()
version = tomllib.loads((root / "Cargo.toml").read_text(encoding="utf-8"))["package"]["version"]
if not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+(?:-alpha\.[0-9]+)?", version):
    raise SystemExit("expected an explicit stable or alpha package version")
if len(sys.argv) not in (2, 3) or (len(sys.argv) == 3 and sys.argv[2] != "--stable"):
    raise SystemExit("usage: package_preview.py BINARY_DIR [--stable]")
stable = len(sys.argv) == 3
if stable and "-alpha." in version:
    raise SystemExit("cannot package an alpha as stable")
status = "stable release" if stable else "engineering preview"

def digest(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()

meta = json.loads(subprocess.check_output([
    "cargo", "metadata", "--locked", "--features", "native-studio",
    "--filter-platform", "x86_64-pc-windows-msvc", "--format-version", "1",
], cwd=root))
out = root / "euphonia-preview"
out.mkdir(exist_ok=False)
name = f"MotifAI-Euphonia-{version}-Windows-x64"
with tempfile.TemporaryDirectory() as tmp:
    staging = Path(tmp) / name
    staging.mkdir()
    for exe in ("motif-studio", "motif-audio", "strudel-forge"):
        source = release / f"{exe}.exe"
        with source.open("rb") as binary:
            if binary.read(2) != b"MZ":
                raise ValueError(f"{source.name} is not a Windows executable")
        shutil.copy2(source, staging / source.name)
    for relative in ("LICENSE", "README.md", "strudel_rules.md", "knowledge", "assets", "docs"):
        source = root / relative
        if source.is_dir():
            shutil.copytree(source, staging / relative)
        else:
            shutil.copy2(source, staging / relative)
    for tracked_text in ("README.md", "LICENSE"):
        (staging / tracked_text).write_bytes(subprocess.check_output(
            ["git", "show", f"HEAD:{tracked_text}"], cwd=root))
    shutil.copy2(root / "examples/scores/afterglow.json", staging / "afterglow.json")
    shutil.copytree(root / "examples/scores", staging / "examples/scores")
    shutil.copytree(root / "examples/strudel", staging / "examples/strudel")
    (staging / "START-HERE.txt").write_text(
        "Run motif-studio.exe for the native workbench. Afterglow is loaded automatically.\n"
        "Choose Open Amethyst demo for an eight-bar Mosaic arrangement. Click a note and use the note editor below the roll.\n"
        "Choose an unused output base path, then Render mix WAV. Preview audio or open the WAV in your system player.\n"
        "Strudel… opens or copies the current arrangement for live coding. Local Composer is optional and uses an installed local Ollama model.\n"
        "The original Ollama/Strudel terminal entry point is strudel-forge.exe. Run it from this folder.\n"
        f"This Windows build is unsigned ({status}). Verify its SHA-256 before use.\n", encoding="utf-8")

    notices = staging / "THIRD-PARTY"
    notices.mkdir()
    inventory = []
    for package in sorted(meta["packages"], key=lambda p: (p["name"], p["version"])):
        if package["source"] is None:
            continue
        directory = Path(package["manifest_path"]).parent.resolve()
        if not package["license"] and not package["license_file"]:
            raise ValueError(f"Missing license metadata for {package['name']}")
        entry = dict(name=package["name"], version=package["version"],
                     license=package["license"], repository=package["repository"], notices=[])
        candidates = set()
        declared = package["license_file"]
        if declared:
            candidates.add((directory / declared).resolve())
        for item in directory.rglob("*"):
            text_name = item.name.casefold()
            if item.is_file() and (
                text_name.startswith(("license", "copying", "notice", "copyright", "ofl"))
                or ("license" in text_name and item.suffix.lower() in (".txt", ".md"))
            ):
                candidates.add(item.resolve())
        for source in sorted(candidates):
            relative = source.relative_to(directory)
            if source.stat().st_size > 2 * 1024 * 1024:
                raise ValueError(f"Unusually large notice for {package['name']}")
            target = notices / (package["name"] + "-" + package["version"]) / relative
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(source, target)
            entry["notices"].append(target.relative_to(staging).as_posix())
        inventory.append(entry)
    (notices / "inventory.json").write_text(json.dumps(inventory, indent=2) + "\n", encoding="utf-8")
    payload = {
        "version": version, "commit": commit, "target": "x86_64-pc-windows-msvc",
        "status": status,
        "files": {p.relative_to(staging).as_posix(): digest(p)
                  for p in sorted(staging.rglob("*")) if p.is_file()},
    }
    (staging / "manifest.json").write_text(json.dumps(payload, indent=2) + "\n", encoding="utf-8")
    archive = out / (name + ".zip")
    with zipfile.ZipFile(archive, "x", zipfile.ZIP_DEFLATED, compresslevel=6) as zip_out:
        for item in sorted(staging.rglob("*")):
            if item.is_file():
                # Packaged upstream notices may preserve epoch timestamps.
                # Use a fixed legal ZIP timestamp without changing any bytes.
                entry = zipfile.ZipInfo(item.relative_to(staging).as_posix(), (1980, 1, 1, 0, 0, 0))
                entry.compress_type = zipfile.ZIP_DEFLATED
                entry.external_attr = 0o100644 << 16
                with item.open("rb") as source, zip_out.open(entry, "w") as target:
                    shutil.copyfileobj(source, target)
    with zipfile.ZipFile(archive) as zipped:
        if zipped.testzip() is not None:
            raise ValueError("Corrupt package")
        for item, expected in payload["files"].items():
            if hashlib.sha256(zipped.read(item)).hexdigest() != expected:
                raise ValueError(f"Archive digest mismatch for {item}")
    shutil.copy2(staging / "manifest.json", out / "manifest.json")
    (out / "SHA256SUMS.txt").write_text(f"{digest(archive)}  {archive.name}\n", encoding="utf-8")
    print(archive)
