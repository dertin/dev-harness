"""Build a self-contained local marketplace from an explicit list of public package files."""

import argparse
import json
from pathlib import Path
import tempfile


ROOT = Path(__file__).resolve().parents[1]
MARKETPLACE = Path(".agents/plugins/marketplace.json")
SKILLS = (
    "dev-harness", "choose-mode", "learn-the-change", "plan-the-fix", "verify-the-change",
    "assess-understanding", "translate-faithfully", "prepare-the-pr", "understand-pr-feedback",
)
FILES = ("plugin.json", ".claude-plugin/plugin.json", "README.md", "docs/assistance-modes.md", "bin/dev-harness",
         "Cargo.toml", "Cargo.lock", "LICENSE",
         *(f"src/{module}.rs" for module in (
             "main", "assessment", "checks", "cli", "git", "policy", "pull", "report", "steps", "store",
         )),
         *(f"skills/{name}/SKILL.md" for name in SKILLS))


def source_bytes(relative):
    base = ROOT if relative in ("README.md", "docs/assistance-modes.md", MARKETPLACE) else ROOT / "plugins/dev-harness"
    path = base / relative
    if path.resolve() != path or not path.is_file():
        raise ValueError(f"Expected a regular package source file at {path}.")
    return path.read_bytes()


def matches(existing, expected):
    if existing.is_symlink() or not existing.is_dir():
        return False
    if {p.relative_to(existing) for p in existing.rglob("*")} != {p.relative_to(expected) for p in expected.rglob("*")}:
        return False
    for src in expected.rglob("*"):
        dest = existing / src.relative_to(expected)
        if dest.is_symlink() or dest.is_dir() != src.is_dir():
            return False
        if src.is_file() and (not dest.is_file() or dest.read_bytes() != src.read_bytes()
                              or dest.stat().st_mode & 0o111 != src.stat().st_mode & 0o111):
            return False
    return True


def build(output):
    output.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=output.parent) as temporary:
        stage = Path(temporary) / "bundle"
        for relative in FILES:
            dest = stage / "dev-harness" / relative
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_bytes(source_bytes(relative))
            dest.chmod(0o755 if relative == "bin/dev-harness" else 0o644)
        manifest = json.loads(source_bytes(MARKETPLACE))
        manifest["name"] = "dev-harness-local"
        manifest["plugins"][0]["source"] = "./dev-harness"
        dest = stage / MARKETPLACE
        dest.parent.mkdir(parents=True)
        dest.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
        if not output.exists() and not output.is_symlink():
            try:
                stage.rename(output)
                return
            except OSError:
                if not output.exists():
                    raise
        if not matches(output, stage):
            raise ValueError(f"{output} already contains different files. Use --output with a fresh directory.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, default=ROOT / "dist", help="new marketplace directory")
    output = parser.parse_args().output.absolute()
    try:
        build(output)
    except (OSError, ValueError) as exc:
        parser.exit(1, f"dev-harness package: {exc}\n")
    print(output)
