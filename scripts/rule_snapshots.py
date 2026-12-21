import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
from pathlib import Path
import re
import sys
from urllib.request import urlopen


ROOT = Path(__file__).resolve().parents[1]
RULES = ROOT / "base" / "rules"
VENDOR = RULES / "vendor"
LOCK = RULES / "rules.lock.json"
RULE_ID = re.compile(r"[a-z0-9]+(?:-[a-z0-9]+)*")
SHA = re.compile(r"[0-9a-f]{40}")
TEMPLATE_CALL = re.compile(r'\b(rule_snapshot|rule_url)\("([^"]+)"\)')


def catalog(manifest):
    snapshots = {}
    device = set()
    licenses = {}
    for repository, source in manifest["sources"].items():
        if not re.fullmatch(r"[\w.-]+/[\w.-]+", repository):
            raise ValueError(f"invalid upstream repository: {repository}")
        bundled = source.get("snapshots", {})
        if bundled:
            commit = source.get("commit", "")
            if not SHA.fullmatch(commit):
                raise ValueError(f"{repository} needs a full Git commit")
            upstream = f"https://raw.githubusercontent.com/{repository}/{commit}"
            licenses[VENDOR / repository / "LICENSE"] = f"{upstream}/LICENSE"
            for name, rule_path in bundled.items():
                if name in snapshots or Path(rule_path).suffix not in (".list", ".yaml"):
                    raise ValueError(f"invalid or duplicate snapshot: {name}")
                path = VENDOR / (name + Path(rule_path).suffix)
                snapshots[name] = (path, f"{upstream}/{rule_path}")
        for name in source.get("device", {}):
            if name in device:
                raise ValueError(f"duplicate device rule: {name}")
            device.add(name)
    if not all(RULE_ID.fullmatch(name) for name in set(snapshots) | device):
        raise ValueError("invalid rule ID")
    return snapshots, device, licenses


def check_templates(snapshots, device):
    used = {"rule_snapshot": set(), "rule_url": set()}
    for directory in ("config", "base"):
        for template in (RULES.parent / directory).iterdir():
            if template.is_file():
                text = template.read_text(encoding="utf-8")
                if re.search(r"(?m)^ruleset(?:_exclude)?=.*https?://", text):
                    raise ValueError(f"use a rule snapshot in {template.relative_to(ROOT)}")
                for function, name in TEMPLATE_CALL.findall(text):
                    used[function].add(name)
    for function, known in (("rule_snapshot", set(snapshots)), ("rule_url", device)):
        if used[function] != known:
            raise ValueError(
                f"{function}: unknown {sorted(used[function] - known)}; "
                f"unused {sorted(known - used[function])}"
            )


def digest(content):
    return hashlib.sha256(content).hexdigest()


def snapshot_digest(path, content):
    text = content.decode("utf-8-sig")
    if path.suffix == ".yaml":
        valid = re.search(r"(?m)^payload:\s*$", text) and re.search(r"(?m)^\s+-\s+\S", text)
    else:
        valid = re.search(r"(?m)^[A-Z][A-Z0-9-]+,\S", text)
    if not valid:
        raise ValueError(f"invalid or empty rules in {path.relative_to(ROOT)}")
    return digest(content)


def bundle_revision(digests, snapshots):
    entries = [(name, snapshots[name][0].suffix, digests[name]) for name in sorted(digests)]
    return digest(json.dumps(entries, separators=(",", ":")).encode())


def download(url):
    with urlopen(url, timeout=30) as response:
        return response.read()


def verify(manifest):
    snapshots, device, licenses = catalog(manifest)
    check_templates(snapshots, device)
    digests = {
        name: snapshot_digest(path, path.read_bytes()) for name, (path, _) in snapshots.items()
    }
    for path in licenses:
        digests[path.relative_to(VENDOR).as_posix()] = digest(path.read_bytes())
    if digests != manifest["digests"]:
        raise ValueError("snapshot or license digest mismatch")
    rule_digests = {name: digests[name] for name in snapshots}
    if bundle_revision(rule_digests, snapshots) != manifest["revision"]:
        raise ValueError("bundle revision mismatch")
    expected = {path for path, _ in snapshots.values()} | set(licenses)
    actual = {path for path in VENDOR.rglob("*") if path.is_file()}
    if actual != expected:
        raise ValueError(f"unexpected vendor files: {sorted(actual - expected)}")
    print(f"Verified {len(snapshots)} snapshots and {len(device)} device URLs")


def update(manifest, repository, commit):
    if repository:
        source = manifest["sources"].get(repository)
        if not source or not source.get("snapshots"):
            raise ValueError(f"no bundled snapshots for {repository}")
        if commit:
            source["commit"] = commit
    snapshots, device, licenses = catalog(manifest)
    check_templates(snapshots, device)
    upstream_prefix = f"https://raw.githubusercontent.com/{repository}/" if repository else ""
    sources = dict(snapshots)
    sources.update({path.relative_to(VENDOR).as_posix(): (path, url) for path, url in licenses.items()})
    selected = [(name, path, url) for name, (path, url) in sources.items() if url.startswith(upstream_prefix)]
    with ThreadPoolExecutor(max_workers=8) as workers:
        downloaded = list(workers.map(download, (url for _, _, url in selected)))
    files = {path: content for (_, path, _), content in zip(selected, downloaded)}
    digests = {}
    for name, (path, _) in sources.items():
        content = files[path] if path in files else path.read_bytes()
        digests[name] = snapshot_digest(path, content) if name in snapshots else digest(content)
    manifest["digests"] = dict(sorted(digests.items()))
    manifest["revision"] = bundle_revision(
        {name: digests[name] for name in snapshots}, snapshots
    )
    for path, content in files.items():
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(content)
    LOCK.write_bytes((json.dumps(manifest, indent=2) + "\n").encode())
    verify(manifest)


def main():
    parser = argparse.ArgumentParser(description="Verify or refresh bundled rule snapshots")
    parser.add_argument("action", choices=["check", "update"])
    parser.add_argument("--repository", help="update only this owner/repository")
    parser.add_argument("--commit", help="use this full commit for --repository")
    args = parser.parse_args()
    if args.commit and not args.repository:
        parser.error("--commit requires --repository")
    if args.action == "check" and args.repository:
        parser.error("--repository is only valid for updates")
    try:
        manifest = json.loads(LOCK.read_bytes())
        if args.action == "check":
            verify(manifest)
        else:
            update(manifest, args.repository, args.commit)
    except (OSError, ValueError) as error:
        sys.exit(str(error))


if __name__ == "__main__":
    main()
