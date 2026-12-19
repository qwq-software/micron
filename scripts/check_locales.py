"""Check literal UI keys without treating imported names or shortcuts as copy."""

import re
from pathlib import Path

SOURCE = Path(__file__).resolve().parents[1] / "apps/desktop/src"
LANGUAGE_COUNT = 7
CATALOG = SOURCE / "interface/locale/messages.tsv"
# Dynamic menus are exercised by the editor tests. This scan covers literal
# arguments across panels, dialogs, placeholders, notifications and tooltips.
LITERAL = re.compile(
    r'\b(?:tr|label|bold|notify|tip|translate|placeholder|caption|heading|with_value)'
    r'\(\s*"([^"\n]+)"'
)


def main():
    keys = set()
    errors = []
    for number, line in enumerate(CATALOG.read_text(encoding="utf-8").splitlines(), 1):
        row = line.split("\t")
        key = row[0]
        if key in keys or len(row) != LANGUAGE_COUNT or not all(v.strip() for v in row):
            errors.append(f"{CATALOG}:{number}: duplicate or incomplete row {key!r}")
        keys.add(key)
    for source in sorted(SOURCE.rglob("*.rs")):
        if "locale" in source.parts or "test" in source.name:
            continue
        code = source.read_text(encoding="utf-8")
        for match in LITERAL.finditer(code):
            key = match[1]
            if key.startswith(("https://", "http://")) or not re.search("[a-zA-Z]{2}", key):
                continue
            if key not in keys:
                number = code.count("\n", 0, match.start()) + 1
                errors.append(f"{source}:{number}: missing translation for {key!r}")
    if errors:
        raise SystemExit("\n".join(errors))
    print(f"Checked {len(keys)} keys in {LANGUAGE_COUNT} languages")


if __name__ == "__main__":
    main()
