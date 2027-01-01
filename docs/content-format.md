# Content files

Game content is a folder of nine [TOML](https://toml.io/) files. `make check-content FOLDER=path` checks one and lists everything that's wrong with it.
[`crates/content/tests/example/`](../crates/content/tests/example) is a complete, made-up example, and
[`content/`](../content) is the free edition.

`about.toml` has the `title`, a `notice` of whose content it is and how it may be used, and the number of entries of each file under `[counts]`,
so a file that's cut short is noticed. Each other file is a list:

| File | Entries |
|---|---|
| `skills.toml` | `[[skill]]` |
| `backgrounds.toml` | `[[background]]` |
| `foci.toml` | `[[focus]]` |
| `techniques.toml` | `[[technique]]` |
| `armor.toml` | `[[armor]]` |
| `weapons.toml` | `[[weapon]]` |
| `gear.toml` | `[[gear]]` |
| `packages.toml` | `[[package]]` |

Every entry has a `name`, the `page` of the book and, except for packages, its `text`. Texts mark emphasis with `*asterisks*` and separate paragraphs by a
blank line. Names are unique within a file; armor, weapons and gear share
theirs, since packages refer to them by name. A field that isn't known is a mistake, so typos don't get lost.

## Picking skills

Wherever a skill is gained, it's one of:

| Written | Means |
|---|---|
| `"Baking"` | That skill |
| `["Slap", "Poke"]` | One of these |
| `"any"` | Any skill that isn't psychic |
| `"any combat"`, `"any non-combat"`, `"any psychic"` | Any of that kind |

## Fields

Fields in *italics* may be left out.

**Skills**: `kind` is `"general"` or `"combat"`. Psychic skills are built in.

**Backgrounds**: `free_skill` and three `quick_skills` including the free one, all picked as above. Then six results of `growth` and eight of `learning`. Growth can also raise attributes:
`"+1 any"`, `"+2 physical"`, `"+2 mental"`.

**Foci**: `kind` is `"combat"`, `"non_combat"` or `"psychic"`. *`audience`* is `"psychics"` or `"not_psychics"` if it isn't for everyone, and *`repeatable`* is
true if it can be taken again for another skill. One or two `[[focus.level]]` follow, each with a `text` and *`effects`*.

**Techniques**: `discipline`, `level` from 0 for the core technique to 4, and `stands_alone`, false if it only improves another technique.
Core techniques have `by_level`, five texts for skill levels 0 to 4.

**Armor**: `armor_class`, *`shield`*, and `protection`, which is `"primitive"`, `"modern"` or `"powered"`.

**Weapons**: `kind` is `"melee"`, `"ranged"` or `"heavy"`. `skills` and `attributes` are lists of which the best one
counts, and at least one of the skills is a combat skill. Both are empty for what's placed instead of aimed. `damage` is such as `"1d6+1"`, and
*`adds_skill`* adds the skill level to it, as for unarmed attacks. Ranged and heavy
weapons need a `range` of `[normal, maximum]` in meters. *`shock`* is `{ points = 1, armor_class = 12 }`, for melee weapons only. Also *`magazine`*,
*`reload_actions`* (1), *`burst`*, *`suppresses`* and *`hit_bonus`* (0). A weapon with a magazine needs `ammunition`: `{ item = "Apples" }` for
gear that fills it, or `{ credits = 25 }` for what each shot costs if no gear does.

**Gear**: *`bundle`* is how many together have the encumbrance (1). *`worn`* is true for what counts as Readied while it's used, like a backpack. Ammunition has either *`rounds`*, how many loose rounds one holds, or
*`rechargeable`*, true for a cell that fills a magazine of any size.

**Armor, weapons and gear** all have `cost` in credits or `"not listed"`, `encumbrance` in items or `"mounted"`, and `tech_level` from 0 to 6.

**Packages**: `credits` and `items`, each `{ item = "Apples", count = 6, called = "Lunch" }`. *`count`* is 1 if left out, and *`called`* is for a package
that uses another name for the item.

## Effects

What the engine works out by itself. Anything else a focus does is only in its text, for the players to apply.

| Effect | Means |
|---|---|
| `{ bonus_skill = "Baking" }` | Gain a skill, or pick one as above |
| `{ hit_points_per_level = 2 }` | More maximum hit points per character level |
| `{ maximum_effort = 1 }` | More maximum Effort for a psychic |
| `{ fixed_effort = 1 }` | The maximum Effort of somebody who isn't a psychic. The highest one counts |
| `{ lone_techniques = 1 }` | Techniques for somebody who isn't a psychic |
| `{ psychic_points_per_level = 1 }` | Skill points each level for the discipline chosen with the focus |
| `{ skill_damage = "Slap" }` | The level of that skill is added to the damage and Shock of attacks made with it |
| `{ innate_armor_class = { base = 15, half_level = true } }` | Armor class without armor, plus half the character level, rounded up, if `half_level` is true |

Creation applies them, except for `psychic_points_per_level`, which comes with advancement.
