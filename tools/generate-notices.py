"""Rebuild THIRD_PARTY_NOTICES.txt with Python 3.10+ and local Cargo sources.

Run after fetching the locked Windows dependencies for both manifests.
Use --check to verify the checked-in file without changing it.
"""
import argparse
import json
import re
import subprocess
from pathlib import Path
from textwrap import dedent

ROOT = Path(__file__).resolve().parents[1]
OUTPUT = ROOT / "THIRD_PARTY_NOTICES.txt"
TARGET = "x86_64-pc-windows-msvc"
# AccessKit 0.17.1 references this file in common/src/lib.rs, but the
# crates.io package omits it. Pinned to the published .cargo_vcs_info.json.
CHROMIUM = "https://github.com/AccessKit/accesskit/blob/405d578cdfd8496ee79020d24cfaac8c29a8a48f/LICENSE.chromium"


def graph(manifest):
    def cargo(*args):
        return subprocess.check_output(
            ["cargo", *args, "--manifest-path", manifest, "--frozen"],
            cwd=ROOT, encoding="utf-8"
        )

    # Metadata includes optional dependencies even if not selected.
    # Restrict it to the normal + build tree for this platform.
    tree = cargo("tree", "--target", TARGET, "--edges", "normal,build",
                 "--prefix", "none", "--format", "{p}", "--charset", "ascii")
    keys = {tuple(line.split()[:2]) for line in tree.splitlines()}
    meta = json.loads(cargo("metadata", "--format-version", "1",
                            "--filter-platform", TARGET))
    result = {}
    for package in meta["packages"]:
        key = (package["name"], "v" + package["version"])
        if key not in keys:
            continue
        keys.remove(key)
        if package["id"] == meta["resolve"]["root"]:
            continue
        if not (package["source"] or "").startswith("registry+"):
            raise ValueError(f"Check dependency source for {key}")
        result[key] = package
    if keys:
        raise ValueError(f"Missing package metadata for {keys}")
    return result


def read(path):
    return path.read_text(encoding="utf-8-sig").strip("\n")


def notices(package, common):
    name = package["name"]
    directory = Path(package["manifest_path"]).parent
    # Include any nested source notices as well, e.g. tracing-core's spin.
    files = sorted(f for f in directory.rglob("*") if f.is_file()
                   and not set(f.relative_to(directory).parts) & {"tests", "benches"}
                   and re.match("^(copying|licen[cs]e|unlicen[cs]e|notice|copyright)",
                                f.name, re.I))
    for path in files:
        yield path.relative_to(directory).as_posix(), read(path)

    # For crates that don't ship a standalone licence file, use a matching
    # standard licence from the locked registry. Prefer Apache where offered.
    if not files:
        licence = package["license"]
        if licence in ("Apache-2.0", "MIT OR Apache-2.0",
                        "(MIT OR Apache-2.0) AND OFL-1.1 AND Ubuntu-font-1.0"):
            yield "Apache-2.0", common["Apache-2.0"]
        elif licence == "BSL-1.0":
            yield "BSL-1.0", common["BSL-1.0"]
        else:
            raise ValueError(f"Missing licence for {name} ({licence})")
        authors = [author.split("<")[0].strip() for author in package["authors"]]
        copyrights = sorted({line[3:] for path in directory.rglob("*.rs")
                             for line in read(path).splitlines()
                             if line.startswith("// Copyright ")})
        if authors or copyrights:
            yield "Herkunft", "\n".join(["Cargo authors: " + ", ".join(authors),
                                         *copyrights])

    if name.startswith("accesskit") and name != "accesskit_winit":
        yield "LICENSE.chromium", CHROMIUM + "\n\n" + read(ROOT / "tools/LICENSE.chromium")
    elif name == "khronos_api":
        for path in ("api/xml/gl.xml", "api/xml/wgl.xml", "api_egl/api/egl.xml"):
            header = read(directory / path).splitlines()[3:]
            notice = dedent("\n".join(header)).split("--", 1)[0].strip()
            if not notice.startswith("Copyright") or len(notice) > 2000:
                raise ValueError("Check Khronos registry copyright header")
            yield path, notice
    elif name == "epaint_default_fonts":
        # Additional copyright lines taken from the TTF 'name' table (ID 0).
        font_files = {
            "Hack-Regular.ttf": ("Hack-Regular.txt", ""),
            "NotoEmoji-Regular.ttf": ("OFL.txt", "Copyright 2013 Google Inc. All Rights Reserved."),
            "Ubuntu-Light.ttf": ("UFL.txt", "Copyright 2011 Canonical Ltd.  Licensed under the Ubuntu Font Licence 1.0"),
            "emoji-icon-font.ttf": ("emoji-icon-font-mit-license.txt", ""),
        }
        fonts = directory / "fonts"
        if {f.name for f in fonts.glob("*.ttf")} != font_files.keys():
            raise ValueError("Check font inventory")
        for font, (file, credit) in font_files.items():
            if credit and credit.encode("utf-16-be") not in (fonts / font).read_bytes():
                raise ValueError(f"Check attribution for {font}")
            yield f"{font} ({file})", (credit + "\n\n" + read(fonts / file)).strip()


def generate():
    app = graph("Cargo.toml")
    setup = graph("setup/Cargo.toml")
    packages = app | setup
    sources = {p["name"]: Path(p["manifest_path"]).parent for p in packages.values()}
    common = {"Apache-2.0": read(sources["ahash"] / "LICENSE-APACHE"),
              "BSL-1.0": read(sources["error-code"] / "LICENSE")}
    lines = [
        "ScreenCraft – Hinweise zu Drittsoftware",
        "======================================",
        "",
        f"Windows ({TARGET}), einschließlich Build-Abhängigkeiten",
        f"Programm (P) – {len(app)} Pakete    Setup (S) – {len(setup)} Pakete",
        f"Insgesamt {len(packages)} verschiedene Paketversionen aus beiden Cargo-Projekten.",
        "",
        "Das Verzeichnis nennt die Lizenzangaben aus den Paketbeschreibungen.",
        "Bei einer Auswahl kann ein einzelner Lizenztext aufgeführt sein.",
        "Die Nummern verweisen auf die folgenden Texte und Urheberhinweise.",
        "Erzeugt mit tools/generate-notices.py aus den gesperrten Paketversionen.",
        "",
    ]
    sections = {}
    for key, package in sorted(packages.items()):
        label = " ".join(key)
        uses = ("P" if key in app else " ") + ("S" if key in setup else " ")
        refs = []
        for origin, body in notices(package, common):
            if not body.strip():
                raise ValueError(f"Empty file in {label}: {origin}")
            canonical = " ".join(body.split())
            idx, refs_for_text, _ = sections.setdefault(
                canonical, (len(sections) + 1, [], body))
            refs_for_text.append(f"  {label} – {origin}")
            refs.append(f"[{idx:03}]")
        lines.append(f"{uses}  {label:<38} {package['license']}  {' '.join(refs)}")
    for idx, names, body in sections.values():
        lines.extend(["", "=" * 70, f"[{idx:03}]", *names, "", body])
    output = "\n".join(lines) + "\n"
    if re.search(r"(?i)\b[a-z]:[\\/]|/(users|home)/|\.cargo[\\/]registry", output):
        raise ValueError("Check for local paths in third party notices")
    return output


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    result = generate()
    if args.check:
        if OUTPUT.read_text(encoding="utf-8") != result:
            raise SystemExit(f"Regenerate {OUTPUT.name} after dependency changes")
    else:
        OUTPUT.write_bytes(result.encode("utf-8"))
    print(OUTPUT.name, len(result.encode("utf-8")), "bytes")
