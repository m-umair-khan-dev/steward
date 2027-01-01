#!/usr/bin/env python3
"""Writes cargo-sources.json for the Flathub build from Cargo.lock.

Flathub builds without network, so every crate is a flatpak-builder source:
the .crate archive from static.crates.io (checked against the checksum in
Cargo.lock), unpacked into cargo/vendor/<name>-<version>, with the
.cargo-checksum.json cargo wants beside it, and a cargo config that points
crates.io at that folder. Same output shape as flatpak-builder-tools'
flatpak-cargo-generator.

Crates from a git repository (Pivot's, at a fixed commit) come as that
commit (a git source), each crate copied into cargo/vendor/<name> with its
Cargo.toml written out whole: workspace inheritance (`version.workspace =
true`, `serde.workspace = true`, `[lints] workspace = true`) does not work
outside the repository's workspace, as `cargo vendor` also knows. The
script checks out each commit once to read those manifests, so it needs
the network; the build does not.

Usage: packaging/flatpak/cargo-sources.py Cargo.lock > cargo-sources.json
"""

import json
import os
import subprocess
import sys
import tempfile
import tomllib
from urllib.parse import parse_qs, urlsplit

VENDOR = "cargo/vendor"
CRATES_IO = "registry+https://github.com/rust-lang/crates.io-index"


GIT_DIR = "cargo/git"


def toml_value(value) -> str:
    if isinstance(value, bool):
        return "true" if value else "false"
    if isinstance(value, (int, float)):
        return str(value)
    if isinstance(value, str):
        return json.dumps(value)
    if isinstance(value, list):
        return "[" + ", ".join(toml_value(v) for v in value) + "]"
    if isinstance(value, dict):
        return "{ " + ", ".join(f"{json.dumps(k)} = {toml_value(v)}" for k, v in value.items()) + " }"
    raise TypeError(f"no TOML for {value!r}")


def toml_text(doc: dict) -> str:
    """A manifest as TOML: top-level tables as [headers] ([[headers]] for
    [[bin]] and the like), a table of plain values inline (dependencies,
    lint levels), a deeper one as a header."""
    out = []

    def table(path: list, body: dict) -> None:
        plain = {k: v for k, v in body.items()
                 if not isinstance(v, dict) or all(not isinstance(x, dict) for x in v.values())}
        nested = {k: v for k, v in body.items() if k not in plain}
        if path and (plain or not nested):
            out.append("[" + ".".join(json.dumps(p) for p in path) + "]")
        for k, v in plain.items():
            out.append(f"{json.dumps(k)} = {toml_value(v)}")
        if path and (plain or not nested):
            out.append("")
        for k, v in nested.items():
            table(path + [k], v)

    for key, body in doc.items():
        if isinstance(body, list) and all(isinstance(b, dict) for b in body):
            for item in body:  # [[bin]], [[test]] and the like
                out.append(f"[[{json.dumps(key)}]]")
                out.extend(f"{json.dumps(k)} = {toml_value(v)}" for k, v in item.items())
                out.append("")
            continue
        if not isinstance(body, dict):
            raise ValueError(f"top-level {key} is not a table")
        table([key], body)
    return "\n".join(out)


def standalone(manifest: dict, workspace: dict, crate_dir: str, root: str) -> dict:
    """The member's manifest with every `workspace = true` filled in."""
    ws_pkg = workspace.get("package", {})
    ws_deps = workspace.get("dependencies", {})
    doc = json.loads(json.dumps(manifest))
    for key, value in list(doc.get("package", {}).items()):
        if isinstance(value, dict) and value.get("workspace") is True:
            doc["package"][key] = ws_pkg[key]

    def fill(deps: dict) -> None:
        for name, spec in list(deps.items()):
            if not (isinstance(spec, dict) and spec.get("workspace") is True):
                continue
            base = ws_deps[name]
            base = {"version": base} if isinstance(base, str) else dict(base)
            if "path" in base:
                base["path"] = os.path.relpath(os.path.join(root, base["path"]), crate_dir)
            extra = {k: v for k, v in spec.items() if k != "workspace"}
            if "features" in extra:
                extra["features"] = sorted(set(base.get("features", [])) | set(extra["features"]))
            base.update(extra)
            deps[name] = base

    for key in ("dependencies", "dev-dependencies", "build-dependencies"):
        fill(doc.get(key, {}))
    for target in doc.get("target", {}).values():
        for key in ("dependencies", "dev-dependencies", "build-dependencies"):
            fill(target.get(key, {}))
    if doc.get("lints", {}).get("workspace") is True:
        doc["lints"] = workspace.get("lints", {})
    return doc


def git_sources(source: str, names: list) -> tuple:
    """Flatpak sources and the cargo config for the crates of one git commit."""
    url = source.removeprefix("git+")
    repo, _, commit = url.partition("#")
    parts = urlsplit(repo)
    bare = f"{parts.scheme}://{parts.netloc}{parts.path}"
    query = {k: v[0] for k, v in parse_qs(parts.query).items()}
    checkout = f"{GIT_DIR}/{os.path.basename(parts.path)}-{commit[:7]}"
    sources = [{"type": "git", "url": bare, "commit": commit, "dest": checkout}]
    with tempfile.TemporaryDirectory() as tmp:
        run = lambda *args: subprocess.run(["git", "-C", tmp, *args], check=True, capture_output=True)
        run("init", "-q")
        run("fetch", "-q", "--depth", "1", bare, commit)
        run("checkout", "-q", "FETCH_HEAD")
        with open(os.path.join(tmp, "Cargo.toml"), "rb") as f:
            workspace = tomllib.load(f).get("workspace", {})
        members = {}
        for dirpath, _dirs, files in os.walk(tmp):
            if "Cargo.toml" in files and "/.git" not in dirpath and "/target" not in dirpath:
                with open(os.path.join(dirpath, "Cargo.toml"), "rb") as f:
                    manifest = tomllib.load(f)
                name = manifest.get("package", {}).get("name")
                if name:
                    members[name] = (os.path.relpath(dirpath, tmp), manifest)
        for name in names:
            if name not in members:
                sys.exit(f"{name}: not found at {bare} {commit}")
            rel, manifest = members[name]
            dest = f"{VENDOR}/{name}"
            sources.append({"type": "shell", "commands": [f'cp -r "{checkout}/{rel}" "{dest}"']})
            sources.append({
                "type": "inline",
                "contents": toml_text(standalone(manifest, workspace, os.path.join(tmp, rel), tmp)),
                "dest": dest,
                "dest-filename": "Cargo.toml",
            })
            sources.append({
                "type": "inline",
                "contents": json.dumps({"package": None, "files": {}}),
                "dest": dest,
                "dest-filename": ".cargo-checksum.json",
            })
    config = f'[source.{json.dumps(source.partition("#")[0])}]\ngit = {json.dumps(bare)}\n'
    for key in ("rev", "tag", "branch"):
        if key in query:
            config += f"{key} = {json.dumps(query[key])}\n"
    config += 'replace-with = "vendored-sources"\n\n'
    return sources, config


def main(lock_path: str) -> None:
    with open(lock_path, "rb") as f:
        lock = tomllib.load(f)
    sources = []
    git = {}
    for pkg in lock["package"]:
        source = pkg.get("source")
        if source is None:
            continue  # a crate of this workspace
        if source.startswith("git+"):
            git.setdefault(source, []).append(pkg["name"])
            continue
        if source != CRATES_IO:
            sys.exit(f"{pkg['name']}: only crates.io and git sources are handled, got {source}")
        name, version, checksum = pkg["name"], pkg["version"], pkg["checksum"]
        dest = f"{VENDOR}/{name}-{version}"
        sources.append({
            "type": "archive",
            "archive-type": "tar-gzip",
            "url": f"https://static.crates.io/crates/{name}/{name}-{version}.crate",
            "sha256": checksum,
            "dest": dest,
        })
        sources.append({
            "type": "inline",
            "contents": json.dumps({"package": checksum, "files": {}}),
            "dest": dest,
            "dest-filename": ".cargo-checksum.json",
        })
    git_config = ""
    for source, names in git.items():
        more, config = git_sources(source, names)
        sources.extend(more)
        git_config += config
    sources.append({
        "type": "inline",
        "contents": (
            "[source.vendored-sources]\n"
            f'directory = "{VENDOR}"\n\n'
            + git_config
            + "[source.crates-io]\n"
            'replace-with = "vendored-sources"\n'
        ),
        "dest": "cargo",
        "dest-filename": "config.toml",
    })
    json.dump(sources, sys.stdout, indent=4)
    sys.stdout.write("\n")


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else "Cargo.lock")
