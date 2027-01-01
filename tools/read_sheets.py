"""Writes the numbers of the character sheets in vendor/characters/ to sheets.tsv there, for the test
`real_sheets`. Needs pdftotext. Run it with `make sheets`. Nothing of it may be committed."""

import re
import subprocess
import sys
from pathlib import Path

from pypdf import PdfReader

FOLDER = Path(__file__).resolve().parent.parent / "vendor" / "characters"
ATTRIBUTES = ["Strength", "Dexterity", "Constitution", "Intelligence", "Wisdom", "Charisma"]
DISCIPLINES = ["Biopsionics", "Metapsionics", "Precognition", "Telekinesis", "Telepathy", "Teleportation"]
COLUMNS = ["file", "level", "class", *ATTRIBUTES, "Physical", "Evasion", "Mental", "attack", "effort",
           "disciplines", "psychic_training", "readied", "stowed", "move"]


def number(text):
    return str(int(text.replace("\u2212", "-").replace("+", "")))


def from_form(path, fields):
    get = lambda name: str((fields.get(name) or {}).get("/V") or "").strip()
    cls = get("Class")
    if cls == "Adventurer":
        cls = get("Class Details")
    skills = [f"{d}={number(get(d + ' Skill'))}" for d in DISCIPLINES if get(d + " Skill")]
    training = any("psychic training" in get(f"Focus {i}").lower() for i in range(1, 7))
    return [path.name, number(get("Level")), cls, *(number(get(a + " Score")) for a in ATTRIBUTES),
            *(number(get(s + " Save")) for s in ("Physical", "Evasion", "Mental")),
            number(get("Base Attack Bonus")), get("Max Effort") or "-", ",".join(skills) or "-",
            str(int(training)), "-", "-", "-"]


def from_freebooter(path):
    text = subprocess.run(["pdftotext", "-layout", path, "-"], check=True, capture_output=True, text=True).stdout

    def find(pattern, default=None):
        match = re.search(pattern, text)
        if match:
            return match.group(1)
        if default is None:
            raise ValueError(f"{path.name}: nothing matches {pattern}")
        return default

    cls = find(r"Class: (.+?) {2,}")
    cls = re.sub(r"Adventurer \((.+)\)", r"\1", cls)
    line = find(r"Psychic Disciplines & Techniques: (.+)", "")
    skills = [f"{d}={n}" for d, n in re.findall(r"(\w+)-(\d) \(", line)]
    return [path.name, find(r"Level: (\d+)"), cls,
            *(find(rf"\b{a[:3].upper()} (\d+)") for a in ATTRIBUTES),
            *(find(rf"{s} (\d+)") for s in ("Physical", "Evasion", "Mental")),
            number(find(r"Base Attack ([+-]\d+)")), find(r"Effort: (\d+)", "-"), ",".join(skills) or "-",
            str(int("Psychic Training-" in text)), find(r"Readied Items: (\d+)"), find(r"Stowed Items: (\d+)"),
            find(r"Move (\d+)m")]


rows, left_out = [], []
for path in sorted(FOLDER.rglob("*.pdf")):
    reader = PdfReader(path)
    fields = reader.get_fields() or {}
    if (fields.get("Strength Score") or {}).get("/V"):
        rows.append(from_form(path, fields))
    elif "pdfmake" in str((reader.metadata or {}).get("/Producer")):
        rows.append(from_freebooter(path))
    else:
        left_out.append(path.name)
if not rows:
    sys.exit(f"no character sheets in {FOLDER}")
(FOLDER / "sheets.tsv").write_text("\n".join("\t".join(r) for r in [COLUMNS, *rows]) + "\n", encoding="utf-8")
print(f"{len(rows)} sheets read. Left out, as a scan or empty: {', '.join(left_out) or 'none'}")
