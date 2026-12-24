---
status: accepted
owner: Julian Molina
updated: 2026-12-23
related: [../../AGENTS.md, ../../../../../nuclearlang/docs/07-reference/diagram.md]
---
# How a project becomes a diagram

```
a .nuc saved ─► language server / nuclear check ─► .nuclear/diagram.nucd
                                                       │ FileSystemWatcher
the column's click ─► DiagramsPanel.go(file) ──┐       ▼
the editor's file ──► onDidChangeActiveEditor ─┴─► DiagramsPanel ── state, focus, code ──► the page
                                                       ▲                                    │ parse → sceneOf → layout
the tree's selection ◄── onSelect ── select, open, code, project, make ◄───────────────────┘
```

- **The panel** (`panel.ts`) shows one project. `open(root)` watches its `.nuclear/diagram.nucd`; a change sends the text
  again and the page stays where the reader was. A project with no diagram yet has its first one made on opening
  (`nuclear check .`, also the page's button); a check that writes no diagram
  means an older `nuclear`, and the page says so.
- **The workspace** gives the column: the tool's pane is the file tree of the active project with no actions, and its
  `open` message goes to `DiagramsPanel.go` first (a file that is not `.nuc` opens in the editor).
- **The code** of a piece is asked file by file (`code`), from the open document when there is one. Only a file inside
  the project is read or opened.
- **The website** gives the same props with everything in its page (`website/tools/content.mjs`): `embedded` (the wheel
  zooms only after a click) and `files` (its own list of files).

## The levels

`levelsOf` gives the ones above the pieces: `screens` when a screen has an address; `context` with several groups and
something outside; `app` with several groups or something outside. A folder that only configures or starts the app is
not a box of the `app` level. Each level is a scene of boxes and wires:

| Level | Boxes | Wires |
|---|---|---|
| `screens` | each screen in its device, the user | from the view that opens the other screen; dashed when the screen or its manager opens it by itself |
| `context` | the app, the systems | all the links, joined |
| `app` | the groups, the systems they use | the links between groups, joined |
| `group` | its pieces (models only when asked or chosen), what they touch outside, dashed | the links, joined by pair, with the members called |
| `code` | the code of a piece, who comes to it, what it goes to | each on the line that names it |

A piece most screens draw (the layout of a site) shows only its name in a screen, so each screen shows what is its
own (`sharedOf`).

## A screen

`drawn` opens the app's own widgets in place and picks a state of each builder; the frame shows the switches over the
device. `Wire` (`screen.tsx`) draws each view by what its name says it is, `cssOf` (`look.tsx`) with the look the
compiler wrote, `themeOf` with the theme of `MaterialApp` (Material 3's when it has none). It is laid out at the real
size of the phone (393 × 852, the frame of Nuclear Device) and made smaller with CSS `zoom`; it grows when the screen is
longer. A list whose only row reads a value is drawn six times. `sample` gives an example for each value of the code:
by the type of its field in the models, else by its name.

## The export

`Canvas.save` copies the level that is seen, whole, with `html-to-image`. PNG is that; PDF and slides go through the
screens (a page each: what it is, where it goes) or through the levels of the architecture, and come back. HTML is
`pageOf`: the viewer's own bundle, the text, the code and the colours in one file, drawn by `NuclearDiagram.boot()`.
The page gives what it is made of (`page`) and keeps the file (`onSave`: VS Code asks where; a browser downloads it).

## The layout and the zoom

- `layout` puts each box in a column after the ones that lead to it (a link that closes a cycle does not count), orders
  a column by where its links come from, and splits one taller than 1500 px. It runs again when React Flow has
  measured the boxes.
- A wire that would pass behind other boxes goes around them (`viaOf`); one that goes back passes under.
- The wheel over a box, past 1.6 times the zoom that shows everything, goes inside it; under 0.55 times it, up. While
  a level is being framed the wheel does nothing, or its last turns would jump another level.
