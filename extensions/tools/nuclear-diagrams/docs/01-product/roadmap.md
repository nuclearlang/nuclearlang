---
status: accepted
owner: Julian Molina
updated: 2026-12-23
related: [../02-architecture/overview.md]
---
# Roadmap of Nuclear Diagrams

- Editing from the diagram: read only by the user's decision, for now.
- JetBrains and Zed: neither has it. JetBrains could load the same bundle in a JCEF tool window.
- A screen is drawn from its code, not run: an image of the app or of the internet is a grey mark, a `CustomPainter` is
  a plain ring of its first colour, a widget of a library whose name says nothing is a box, and only about 35 icons
  have their drawing. The real screen is Nuclear Device's; its picture could be put in the diagram.
- A web app's screens have the site's structure, not its style sheet: the colours of a `className` are not read.
- A theme's own `textTheme`, `darkTheme` and fonts are not read; a colour made from a seed is close, not Material's exact one.
- A screen opened by an address made at run time (a variable, not a text) has no arrow.
- Export to Mermaid, and to slides with each box as a shape to edit: today a slide has the diagram as a picture.
