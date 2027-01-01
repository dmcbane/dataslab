"""Compares content/ with your own copy of the free edition: every sentence, page, row of the equipment tables and
skill table of the backgrounds.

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


def background_tables(pages):
    """What stands beside each background, in the order of the book."""
    tables = []
    for line in "\n".join(pages).split("\n"):
        if re.search(r"Free Skill\s+d6\s+Growth\s+d8\s+Learning", line):
            tables.append({"skills": [], "growth": {}, "learning": {}})
        if not tables:
            continue
        table = tables[-1]
        grown = r"\+\d (?:Any Stat|Physical|Mental)|Any Skill|[A-Z][a-z]+"
        learned = r"Any Combat|Any Skill|[A-Z][a-z]+(?: or [A-Z][a-z]+)?"
        if row := re.search(rf"\s([1-6])\s+({grown})\s+([1-8])\s+({learned})\s*$", line):
            table["growth"].setdefault(int(row[1]), row[2])
            table["learning"].setdefault(int(row[3]), row[4])
        elif row := re.search(rf"\s([78])\s+({learned})\s*$", line):
            table["learning"].setdefault(int(row[1]), row[2])
        if len(table["skills"]) < 4 and (skill := re.search(r"(?:^|\s)(Any Combat|[A-Z][a-z]+(?: or [A-Z][a-z]+)?)-0(?:\s|$)", line)):
            table["skills"].append(skill[1])
    return tables


def same_skills(ours, book):
    def plain(pick):
        text = " or ".join(pick) if isinstance(pick, list) else pick
        return text.lower().replace(" stat", "").replace(" skill", "")

    return [plain(pick) for pick in ours] == [plain(pick) for pick in book]


def check_backgrounds(pdf):
    """The number of tables, and of those that differ."""
    ours = tomllib.loads((CONTENT / "backgrounds.toml").read_text())["background"]
    first, last = (entries(entry["page"] for entry in ours) + FRONT - 1 for entries in (min, max))
    tables = background_tables(read(pdf, "-layout")[first : last + 1])
    if len(tables) != len(ours):
        sys.exit(f"{len(tables)} skill tables found for {len(ours)} backgrounds")
    odd = 0
    for entry, table in zip(ours, tables):
        for name, mine, book in [
            ("free and quick skills", [entry["free_skill"], *entry["quick_skills"]], table["skills"]),
            ("growth", entry["growth"], [text for _, text in sorted(table["growth"].items())]),
            ("learning", entry["learning"], [text for _, text in sorted(table["learning"].items())]),
        ]:
            if not same_skills(mine, book):
                odd += 1
                print(f"backgrounds.toml, {entry['name']}, {name}: {mine}, in the book {book}")
    return 3 * len(ours), odd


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
    tables, different = check_backgrounds(pdf)
    print(f"{sentences} sentences, {rows} table rows and {tables} lists of skills compared, {odd + different} not in the book")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    main(sys.argv[1])
