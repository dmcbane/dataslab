"""Compares content/ with your own copy of the free edition: every sentence, page and row of the equipment tables.

Usage: python3 tools/check_book.py path/to/StarsWithoutNumberRevised-FreeEdition-122917.pdf
Needs pdftotext. Lists what isn't in the book. Expected there: sentences with a mention of the setting taken out (also where an entry starts with one), two corrected misprints
(Tinker, Punch), and one sentence that a table interrupts in the PDF (Demo Charge).
"""

import re
import subprocess
import sys
import tomllib
from pathlib import Path

CONTENT = Path(__file__).parent.parent / "content"
FRONT = 4  # pages of the PDF before page 1


def read(pdf, *options):
    command = ["pdftotext", *options, pdf, "-"]
    return subprocess.run(command, capture_output=True, text=True, check=True).stdout.split("\f")


def letters(text):
    return re.sub(r"[^a-z0-9]", "", text.replace("ﬁ", "fi").replace("ﬂ", "fl").lower())


def body(page):
    """A page without its footer, such as "26• Quick Character Creation"."""
    return letters("\n".join(line for line in page.split("\n") if "•" not in line))


def texts(entry):
    yield entry.get("text", "")
    yield from entry.get("by_level", [])
    if isinstance(entry.get("level"), list):  # Foci have a list of levels, techniques a number.
        yield from (level["text"] for level in entry["level"])


def encumbrance(entry):
    if entry["encumbrance"] == "mounted":
        return {"*"}
    return {"*", "-", "0"} if entry["encumbrance"] == 0 else {f"{entry['encumbrance']}{'#' if 'bundle' in entry else ''}"}


def cells(kind, entry):
    """What the row of an entry has to contain, each as the possible spellings."""
    level = {str(entry["tech_level"]), "-"} if entry["name"] == "Unarmed attack" else {str(entry["tech_level"])}
    cost = {"*", "-"} if entry["cost"] == "not listed" else {f"{entry['cost']:,}"}
    found = [cost, encumbrance(entry), level]
    if kind == "armor":
        found.append({f"{entry['armor_class']}{'/+1' if entry.get('shield') else ''}"})
    if kind == "weapons":
        mark = ("*" if entry.get("burst") else "") + ("#" if entry.get("suppresses") else "")
        found.append({entry["damage"] + mark})
        if "range" in entry:
            found.append({"/".join(f"{meters:,}" for meters in entry["range"])})
        if "magazine" in entry:
            found.append({f"{entry['magazine']}{'@' if entry.get('reload_actions') == 2 else ''}"})
        if "shock" in entry:
            found += [{str(entry["shock"]["points"])}, {str(entry["shock"]["armor_class"])}]
        short = {"Strength": "Str", "Dexterity": "Dex"}
        found.append({"/".join(short[attribute] for attribute in entry["attributes"]) or "-"})
    return found


def main(pdf):
    pages = [body(page) for page in read(pdf)]
    lines = [" ".join(line.split()) for page in read(pdf, "-layout") for line in page.split("\n")]
    sentences = rows = odd = 0
    for file in sorted(CONTENT.glob("*.toml")):
        for entries in tomllib.loads(file.read_text()).values():
            for entry in entries if isinstance(entries, list) else []:
                index = entry["page"] + FRONT - 1
                near = "".join(pages[index : index + 3])
                for text in texts(entry):
                    for sentence in re.split(r"(?<=[.!?:])\s+", text):
                        sentences += 1
                        if letters(sentence) not in near:
                            odd += 1
                            print(f"{file.name}, {entry['name']}, page {entry['page']}: {sentence}")
                if "text" in entry and letters(entry["text"])[:20] not in pages[index]:
                    odd += 1
                    print(f"{file.name}, {entry['name']}: doesn't start on page {entry['page']}")
                if "tech_level" in entry and not re.search(r"\(TL\d\)$", entry["name"]):
                    rows += 1
                    name = entry["name"].lower()
                    tails = [line.lower().split(name, 1)[1].split() for line in lines if name + " " in line.lower()]
                    wanted = cells(file.stem, entry)
                    if not any(all({c.lower() for c in cell} & set(tail) for cell in wanted) for tail in tails):
                        odd += 1
                        print(f"{file.name}, {entry['name']}: no row has {wanted}")
    print(f"{sentences} sentences and {rows} table rows compared, {odd} not in the book")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    main(sys.argv[1])
