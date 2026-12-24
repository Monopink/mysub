import argparse
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import re
import sys
from urllib.request import urlopen


ROOT = Path(__file__).resolve().parents[1]
BASE = ROOT / "base"
PUBLIC_RULES = ROOT / "public" / "rules"
CATALOG = ROOT / "scripts" / "rule-artifacts.json"
RULE_RESOURCE_CATALOG = BASE / "config" / "rule-resources.tpl"
RULE_ID = re.compile(r"[a-z0-9]+(?:-[a-z0-9]+)*")
RULE_RESOURCE_ID = re.compile(r'(?m)^    "([a-z0-9-]+)": \{')
RULE_RESOURCE_REFERENCE = re.compile(r'rule_resources\.(?:url|name)\("([a-z0-9-]+)"')
PUBLIC_RULE_URL = re.compile(
    r"https://raw\.githubusercontent\.com/Monopink/mysub/main/public/rules/([^?#\s\"'\\]+)"
)
QUANX_TYPES = {
    "DOMAIN",
    "DOMAIN-SUFFIX",
    "DOMAIN-KEYWORD",
    "IP-CIDR",
    "SRC-IP-CIDR",
    "GEOIP",
    "MATCH",
    "FINAL",
    "USER-AGENT",
    "HOST",
    "HOST-SUFFIX",
    "HOST-KEYWORD",
}


def catalog(manifest):
    published = manifest.get("published", {})
    if not isinstance(published, dict):
        raise ValueError("rules catalog must contain a published mapping")

    outputs = set()
    for rule_id, rule in published.items():
        if not RULE_ID.fullmatch(rule_id) or not isinstance(rule, dict):
            raise ValueError(f"invalid published rule: {rule_id}")
        output = rule.get("output", "")
        output_path = Path(output)
        if (
            not output
            or output_path.is_absolute()
            or ".." in output_path.parts
            or output in outputs
        ):
            raise ValueError(f"invalid or duplicate published output for {rule_id}")
        source = rule.get("source")
        if source:
            repository = source.get("repository", "")
            if not re.fullmatch(r"[\w.-]+/[\w.-]+", repository):
                raise ValueError(f"invalid artifact source repository for {rule_id}")
            if not re.fullmatch(r"[\w.-]+", source.get("branch", "")):
                raise ValueError(f"invalid artifact source branch for {rule_id}")
            path = source.get("path", "")
            if not path or Path(path).is_absolute() or ".." in Path(path).parts:
                raise ValueError(f"invalid artifact source path for {rule_id}")
        outputs.add(output)
    return outputs


def check_templates(outputs):
    used = set()
    rule_resources = set()
    used_rule_resources = set()
    for directory in ("config", "base"):
        for template in (BASE / directory).rglob("*"):
            if not template.is_file():
                continue
            text = template.read_text(encoding="utf-8")
            if "rule_snapshot(" in text:
                raise ValueError(f"obsolete rule_snapshot() in {template.relative_to(ROOT)}")
            if re.search(r"(?m)^ruleset_exclude=", text):
                raise ValueError(f"obsolete ruleset_exclude in {template.relative_to(ROOT)}")
            used.update(PUBLIC_RULE_URL.findall(text))
            if template == RULE_RESOURCE_CATALOG:
                rule_resources.update(RULE_RESOURCE_ID.findall(text))
            else:
                used_rule_resources.update(RULE_RESOURCE_REFERENCE.findall(text))
    if used != outputs:
        raise ValueError(
            f"published rule references: unknown {sorted(used - outputs)}; "
            f"unused {sorted(outputs - used)}"
        )
    if rule_resources != used_rule_resources:
        raise ValueError(
            f"rule resource references: unknown {sorted(used_rule_resources - rule_resources)}; "
            f"unused {sorted(rule_resources - used_rule_resources)}"
        )


def published_files(published, validate_content=True):
    expected = {rule["output"] for rule in published.values()}
    actual = {
        path.relative_to(PUBLIC_RULES).as_posix()
        for path in PUBLIC_RULES.rglob("*")
        if path.is_file()
    }
    if actual != expected:
        raise ValueError(
            f"published rule files mismatch: missing {sorted(expected - actual)}; "
            f"unexpected {sorted(actual - expected)}"
        )
    for rule in published.values():
        output = rule["output"]
        path = PUBLIC_RULES / output
        content = path.read_bytes()
        if not content.strip():
            raise ValueError(f"published rule is empty: {path.relative_to(ROOT)}")
        if validate_content:
            validate_artifact(rule, content, path)


def validate_artifact(rule, content, path):
    lines = content.decode("utf-8-sig").splitlines()
    normalized = [line.strip() for line in lines if line.strip()]
    transform_name = rule.get("transform")
    if transform_name == "remove-exact":
        remaining = {rule_key(line) for line in normalized} & set(rule.get("remove", []))
        if remaining:
            raise ValueError(
                f"excluded rules remain in {path.relative_to(ROOT)}: {sorted(remaining)}"
            )
    if transform_name in ("telegram-clash", "telegram-classical"):
        if any(line.split(",", 1)[0].upper() == "IP-ASN" for line in normalized):
            raise ValueError(f"unsupported IP-ASN rules remain in {path.relative_to(ROOT)}")
    if transform_name == "telegram-quanx":
        unsupported = {
            line.split(",", 1)[0].upper()
            for line in normalized
            if line.split(",", 1)[0].upper() not in QUANX_TYPES
        }
        if unsupported:
            raise ValueError(
                f"unsupported Quantumult X rules in {path.relative_to(ROOT)}: "
                f"{sorted(unsupported)}"
            )


def payload_lines(text):
    lines = []
    in_payload = False
    for line in text.splitlines():
        if line.strip() == "payload:":
            in_payload = True
            continue
        if in_payload:
            match = re.match(r"^\s+-\s+(.+?)\s*$", line)
            if match:
                rule = match.group(1).strip().strip("\"'")
                if rule:
                    lines.append(rule)
    if not in_payload or not lines:
        raise ValueError("Telegram YAML source has no payload rules")
    return lines


def rule_key(line):
    rule = line.split("//", 1)[0].strip()
    return ",".join(part.strip() for part in rule.split(",")) if rule else ""


def transform(rule, content):
    lines = content.decode("utf-8-sig").splitlines()
    kind = rule.get("transform")
    if kind == "remove-exact":
        excluded = set(rule.get("remove", []))
        filtered = []
        removed = {}
        for line in lines:
            key = rule_key(line)
            if key in excluded:
                rule_type = key.split(",", 1)[0].upper()
                removed[rule_type] = removed.get(rule_type, 0) + 1
            else:
                filtered.append(line)
        total_removed = sum(removed.values())
        if total_removed:
            counts = {**removed, "TOTAL": total_removed}
            updated = []
            for line in filtered:
                match = re.match(r"^(\s*#\s*)([A-Z0-9-]+):\s*(\d+)(\s*)$", line)
                if match and match.group(2) in counts:
                    value = max(0, int(match.group(3)) - counts[match.group(2)])
                    line = f"{match.group(1)}{match.group(2)}: {value}{match.group(4)}"
                updated.append(line)
            filtered = updated
        return "\n".join(filtered) + "\n"
    if kind == "telegram-clash":
        selected = [
            line.strip()
            for line in lines
            if line.strip() and not line.lstrip().startswith("#")
            and line.split(",", 1)[0].upper() != "IP-ASN"
        ]
    elif kind in ("telegram-classical", "telegram-quanx"):
        selected = payload_lines(content.decode("utf-8-sig"))
        if kind == "telegram-classical":
            selected = [line for line in selected if line.split(",", 1)[0].upper() != "IP-ASN"]
        else:
            selected = [
                line
                for line in selected
                if line.split(",", 1)[0].upper() in QUANX_TYPES
            ]
    else:
        raise ValueError(f"unknown artifact transform: {kind}")
    if not selected:
        raise ValueError(f"artifact transform produced no rules: {kind}")
    return "\n".join(selected) + "\n"


def download_artifact(item):
    rule_id, rule = item
    source = rule.get("source")
    if not source:
        return rule_id, None
    url = (
        f"https://raw.githubusercontent.com/{source['repository']}/"
        f"{source['branch']}/{source['path']}"
    )
    with urlopen(url, timeout=30) as response:
        content = response.read()
    return rule_id, transform(rule, content).encode()


def verify(manifest):
    outputs = catalog(manifest)
    check_templates(outputs)
    published_files(manifest["published"])
    print(f"Verified {len(outputs)} published rules and their configuration references")


def update(manifest, rule_id):
    outputs = catalog(manifest)
    check_templates(outputs)
    published = manifest["published"]
    if rule_id:
        if rule_id not in published:
            raise ValueError(f"unknown published rule: {rule_id}")
        selected = [(rule_id, published[rule_id])]
        if not published[rule_id].get("source"):
            raise ValueError(f"{rule_id} is maintained directly in public/rules")
    else:
        selected = [
            (name, rule)
            for name, rule in published.items()
            if rule.get("source")
        ]
    with ThreadPoolExecutor(max_workers=8) as workers:
        artifacts = list(workers.map(download_artifact, selected))
    generated = [(name, content) for name, content in artifacts if content is not None]
    for name, content in generated:
        rule = published[name]
        path = PUBLIC_RULES / rule["output"]
        validate_artifact(rule, content, path)
    for name, content in generated:
        rule = published[name]
        path = PUBLIC_RULES / rule["output"]
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(content)
    published_files(published, validate_content=False)
    print(f"Generated and validated {len(generated)} published rules")


def main():
    parser = argparse.ArgumentParser(description="Verify or refresh published rule artifacts")
    parser.add_argument("action", choices=["check", "update"])
    parser.add_argument("--rule", help="update one generated published rule")
    args = parser.parse_args()
    if args.action == "check" and args.rule:
        parser.error("--rule is only valid for updates")
    try:
        manifest = json.loads(CATALOG.read_bytes())
        if args.action == "check":
            verify(manifest)
        else:
            update(manifest, args.rule)
    except (OSError, ValueError, KeyError) as error:
        sys.exit(str(error))


if __name__ == "__main__":
    main()
