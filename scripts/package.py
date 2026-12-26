"""Package a staged Mica executable and clean source files, excluding user data."""
import argparse
import hashlib
import json
import shutil
import subprocess
import zipfile
from pathlib import Path


def notices():
    args = ["cargo", "metadata", "--format-version", "1", "--locked",
            "--offline", "--filter-platform", "x86_64-pc-windows-gnu"]
    packages = json.loads(subprocess.check_output(args))["packages"]
    result = []
    for dep in sorted(packages, key=lambda dep: dep["name"]):
        if not dep["source"]:
            continue
        name, version = dep["name"], dep["version"]
        base = Path(dep["manifest_path"]).parent
        terms = [x for x in base.iterdir() if x.is_file() and x.name.upper().startswith(
            ("LICENCE", "LICENSE", "COPYING", "NOTICE", "UNLICENSE"))]
        if name == "harfrust" and version == "0.5.2":
            terms.append(Path("notices/harfrust.LICENSE"))
        if name.startswith("lyon_"):
            terms.append(Path("notices/lyon.LICENSE"))
        if not terms:
            raise RuntimeError(f"Missing third-party notice for {name} {version}")
        result.append(f"{name} {version} | {dep['license']}\n{dep['repository'] or 'https://crates.io/crates/'+name}\n")
        for text in sorted(terms):
            result.append(text.name + "\n" + text.read_text(encoding="utf8") + "\n")
    return "\n".join(result)


def main(dst):
    root = Path.cwd()
    assert (root / "Cargo.toml").is_file() and (dst / "mica.exe").is_file()
    (dst / "THIRD-PARTY.txt").write_text(notices(), encoding="utf8")
    names = ["README.md", "Open Mica.cmd", "portable.txt", "starter/credits.json",
             "crates/app/ui/lucide.LICENSE", "crates/draw/art/Fluent.LICENSE",
             "crates/draw/art/Phosphor.LICENSE", "crates/draw/art/distances.json"]
    for name in names:
        shutil.copyfile(name, dst / Path(name).name)
    (dst / "examples").mkdir(exist_ok=True)
    examples = []
    for path in Path("examples").glob("*"):
        if path.is_file() and path.suffix.lower() in {".json", ".toml", ".srt", ".obj"}:
            examples.append(str(path))
            shutil.copyfile(path, dst / path)
    windows = ["mica.exe", "THIRD-PARTY.txt", *[Path(n).name for n in names], *examples]
    source = ["Cargo.toml", "Cargo.lock", "README.md", "Open Mica.cmd",
              "portable.txt", ".gitignore", *examples]
    for folder in ["crates", "starter", "notices", "scripts"]:
        for path in Path(folder).rglob("*"):
            if path.is_file() and path.suffix.lower() in {
                ".rs", ".toml", ".json", ".js", ".css", ".svg", ".html",
                ".bin", ".jpg", ".png", ".py", ".license"
            }:
                source.append(str(path))
    release = []
    for suffix, directory, entries in [("Windows", dst, windows), ("Source", root, source)]:
        file = dst / f"Mica-Studio-0.3-{suffix}.zip"
        with zipfile.ZipFile(file, "w", zipfile.ZIP_DEFLATED, compresslevel=7) as z:
            for name in sorted(entries):
                path = directory / name
                assert path.resolve().is_relative_to(directory.resolve())
                assert not path.is_symlink()
                z.write(path, name)
        with zipfile.ZipFile(file) as z:
            assert z.testzip() is None
            assert not any("session.json" in p or p.startswith("data/") for p in z.namelist())
            print(file.name, len(z.namelist()), "files", file.stat().st_size, "bytes")
        release.append(file.name)
    with (dst / "SHA256SUMS.txt").open("w", encoding="ascii") as sums:
        for name in [*release, "mica.exe", "Nova.mp4"]:
            path = dst / name
            if path.exists():
                sums.write(hashlib.sha256(path.read_bytes()).hexdigest()+"  "+name+"\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("destination", type=Path)
    main(parser.parse_args().destination)

