// How a character looks on paper. All text comes from data.json and is never read as Typst.
#let data = json("data.json")
#let sheet = data.sheet
// Our own texts, in the language of the sheet. pages.rs finds them by this name.
#let word(english) = data.words.at(english)
// A text with something more than letters in its only place.
#let with(text, it) = {
  let (before, after) = text.split(regex("\\{\\w+\\}"))
  [#before#it#after]
}
#let dim = luma(90)
#let line-color = luma(170)
#let accent = rgb("#14525f")

#set document(title: sheet.name)
#set page(
  paper: data.paper,
  margin: (x: 13mm, top: 12mm, bottom: 14mm),
  footer: context text(size: 7pt, fill: dim, grid(
    columns: (1fr, auto),
    sheet.name, [#counter(page).display() / #counter(page).final().at(0)],
  )),
)
#set text(font: data.fonts, size: 8.5pt, lang: data.lang, region: data.region, hyphenate: false)
#set par(leading: 0.5em, spacing: 0.7em)

#let small(it) = text(size: 7pt, fill: dim, it)
#let or-dash(value) = if value == none { "–" } else { str(value) }
#let title(it) = block(
  sticky: true, above: 1.1em, below: 0.6em, width: 100%, fill: accent, inset: (x: 4pt, y: 3pt),
  text(fill: white, weight: "bold", size: 9pt, it),
)
#let boxed = 0.5pt + line-color
// Room to write on.
#let ruled(count) = for _ in range(count) {
  block(height: 6.5mm, width: 100%, above: 0pt, below: 0pt, stroke: (bottom: 0.4pt + line-color))
}

#block(below: 1.1em, text(size: 18pt, weight: "bold", sheet.name))
#grid(
  columns: (2.2fr, 0.6fr, 1.4fr),
  gutter: 4pt,
  ..sheet.facts.slice(0, 3).map(fact => [#small(fact.label)\ #strong(fact.value)]),
)
#let goal = sheet.facts.at(3)
#block(above: 0.9em, below: 1em)[#small(goal.label)\ #goal.value]

#grid(
  columns: (1fr,) * 6,
  gutter: 3pt,
  inset: 4pt,
  ..sheet.attributes.map(line => grid.cell(stroke: boxed, align: center)[
    #small(line.name)\
    #text(size: 15pt, weight: "bold", or-dash(line.score))
    #h(2pt) #text(size: 10pt, line.modifier)
  ]),
)

// What changes at the table gets an empty box, and says how it was when this was printed.
#grid(
  columns: (1fr,) * sheet.trackers.len(),
  gutter: 3pt,
  inset: 4pt,
  ..sheet.trackers.map(line => grid.cell(stroke: 1pt + accent)[
    #grid(
      columns: (1fr, auto),
      strong(line.label),
      if line.of != none { with(word("of {most}"), strong(str(line.of))) },
    )
    #v(13mm)
    #small({
      if line.now != none { with(word("Printed at {now}"), str(line.now)) }
      if line.now != none and line.note != none { data.comma }
      line.note
    })
  ]),
)

#grid(
  columns: (1fr,) * sheet.numbers.len(),
  gutter: 3pt,
  inset: 4pt,
  ..sheet.numbers.map(line => grid.cell(stroke: boxed)[
    #small(line.label)\
    #text(size: 13pt, weight: "bold", or-dash(line.value))\
    #small(line.parts)
  ]),
)

#let rows(columns, header, all, align: top) = table(
  align: align,
  columns: columns,
  stroke: (x: none, y: 0.4pt + line-color),
  inset: (x: 3pt, y: 3pt),
  table.header(..header.map(it => small(it))),
  ..all.flatten(),
)

#for ability in sheet.abilities { block(ability) }

#if sheet.armor.len() > 0 {
  title(word("Armor"))
  rows(
    (2fr, auto, 2fr, auto),
    ("", word("AC"), word("Protection"), ""),
    sheet.armor.map(row => (strong(row.name), row.armor_class, row.protection, small(row.place))),
  )
}

#if sheet.attacks.len() > 0 {
  title(word("Attacks"))
  rows(
    (2fr, auto, auto, 1.5fr, auto, auto, 17mm),
    align: horizon,
    ("", word("To hit"), word("Damage"), word("Shock"), word("Range"), word("Magazine"), word("Rounds left")),
    sheet.attacks.map(line => (
      [#strong(line.name)#if line.stowed { small[ #word("stowed")] }],
      or-dash(line.hit),
      line.damage,
      line.shock,
      line.range,
      if line.magazine != none [#line.magazine#for mode in line.modes [#data.comma#mode]],
      // Only what has a magazine has rounds to count.
      if line.magazine != none { box(width: 100%, height: 5mm, stroke: boxed) },
    )),
  )
}

#let name-of(entry) = [#strong(entry.title)#if entry.about != none { small[ #entry.about] }]

#grid(
  columns: (1fr, 1fr),
  column-gutter: 10pt,
  {
    title(word("Skills"))
    sheet.skills.join(data.comma)
    if sheet.points.len() > 0 { block(small(with(word("Skill points left: {points}"), sheet.points.join(data.comma)))) }
  },
  {
    title(word("Foci"))
    grid(columns: 1fr, row-gutter: 4pt, ..sheet.foci.map(name-of))
  },
)
#if sheet.techniques.len() > 0 {
  title(word("Techniques"))
  grid(columns: (1fr,) * 3, column-gutter: 10pt, row-gutter: 4pt, ..sheet.techniques.map(name-of))
}

#title(word("Gear"))
#if sheet.load != none { block(sheet.load) }
// Side by side, as there can be a lot of it. The number is the encumbrance.
#let pile(it) = {
  block(sticky: true, above: 0.9em, below: 0.4em)[#strong(it.title) #small(word("with encumbrance"))]
  grid(
    columns: (1fr, 1fr),
    column-gutter: 10pt,
    ..it.things.map(thing => grid.cell(
      stroke: (bottom: 0.4pt + line-color),
      inset: (x: 2pt, y: 3pt),
      grid(
        columns: (1fr, auto),
        column-gutter: 4pt,
        [#thing.name#if thing.about.len() > 0 { small[ #thing.about.join(data.comma)] }],
        if thing.items != none { str(thing.items) },
      ),
    )),
  )
}
#for it in sheet.gear { pile(it) }
#block(breakable: false, width: 100%, {
  block(above: 0.9em, below: 0.3em, strong(word("Found and bought")))
  grid(columns: (1fr, 1fr), column-gutter: 10pt, ruled(3), ruled(3))
})

#title(word("Notes"))
#for line in sheet.notes { block(above: 0.4em, below: 0.4em, line) }
#block(breakable: false, width: 100%, ruled(5))

#let texts = (sheet.foci + sheet.techniques).filter(entry => entry.text.len() > 0)
#if texts.len() > 0 {
  pagebreak()
  title(word("Foci and techniques in the rules"))
  columns(2, gutter: 10pt, for entry in texts {
    block(sticky: true, above: 1em, below: 0.4em, name-of(entry))
    for paragraph in entry.text {
      block(above: 0.5em, below: 0.5em, for piece in paragraph {
        if piece.strong { emph(piece.text) } else { piece.text }
      })
    }
  })
}
#if sheet.notice != none { block(above: 1.5em, small(sheet.notice)) }
