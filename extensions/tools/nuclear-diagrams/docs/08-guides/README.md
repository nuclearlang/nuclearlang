---
status: accepted
owner: Julian Molina
updated: 2026-12-23
related: [../../README.md]
---
# Nuclear Diagrams

1. Open it: the **DIAGRAM** tool of the Nuclear workspace (`Ctrl+Alt+D`). With several projects, pick one at the top.
   From a `.nuc` file, the diagram button of the editor's title opens it beside the code.
2. Click a file in the column: the diagram goes to its piece and lights what it touches. The page also follows the
   file you open in the editor.
3. **Screens** (mobile and web) draws each screen in its phone (or browser), with the colours, sizes and texts of your code.
   What only the running app knows has an example (`Todo 1`). A part with a blue outline opens another screen: click it
   to go there. The buttons over a phone (`loading`, `full`, `error`) switch the state the screen is drawn in.
4. **Architecture** goes from the whole to the code: the context (the app and what is outside it), the components of
   the app, the pieces of a component, the code of a piece. Double-click a box, or zoom into it with the wheel, to go
   inside; zoom out, press Escape or use the path at the top to go back. A level that would show a single box is
   left out.
5. Click a piece to read what it is, its methods and fields, who uses it and what it uses. *See the code* goes to the
   code level: who calls it on the left, what it calls on the right, each arrow on its own line. *Open in the editor*
   opens the file.
6. **Models** shows the models and entities of a component and who carries them.

7. **Export**, at the top right, keeps the diagram as a file:
   - *Picture (PNG)*: what you see, whole.
   - *Document (PDF)* and *Slides (PowerPoint)*: in **Screens**, the map and a page for each screen; in
     **Architecture**, a page for each level. The titles and texts of the slides can be edited.
   - *Web page (HTML)*: the interactive diagram in one file that opens with no network. It carries the code of the
     project: share it only with who may read it.

The diagram is read only. It changes when you save a file of the project; if it says there is none yet, press *Check
the project* (the same as `nuclear check`). If it says your `nuclear` does not write diagrams, run `nuclear update` in a
terminal.
