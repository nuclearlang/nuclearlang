# Changelog

All notable changes to the website are written here; versions follow [Semantic Versioning](https://semver.org).

## Unreleased

- Every address answers with its own page (it was a 404 to a search engine): its title, description, text and card for a
  shared link. The sitemap lists the addresses of the app.
- Fixed: after a new version, a browser that had visited the site minutes before could stay on "Loading…". Each version
  now asks for its own content.
- The page of each tool explains examples: its code, what the commands print (run when the site is built) and, in
  Nuclear Diagrams, the interactive diagram of that code. Its strong points are cards.
- The home page links to the sample app beside the guide.
- Page views are counted with GoatCounter, without cookies or personal data: the address is `visits` in `site.toml`.
- The start page of the Mobile platform opens with a finished app: Nuclear Sample, its screens and its repository.
- The tools Nuclear Diagrams and Nuclear Playground have their page, in English and Spanish; Android Studio's says what a save shows.
- Two new guides of the Mobile platform and Nuclear University: notifications (push and local) and the hardware
  (camera, codes, Bluetooth).
- A page no longer starts with its document's own header (status, owner, updated): it was shown as text in 53 pages,
  their side index and the search.
- Six guides no longer show internal notes to their authors.
- The home page shows the code as a diagram, before the extension's section: a mobile app, a backend and a web app of
  the tree in the extension's own viewer (Nuclear Diagrams), to click, zoom and export, in English and Spanish.
- Nuclear University (`/university`, a link of the top bar): a track for the language and one per platform, each
  the lessons of one app in order; a lesson not written yet is shown as "Soon". Every lesson of the three
  platforms has its page; the lesson on state is one page for mobile and web.
- A platform's page lists its documents by what the reader needs: Learn, Do a task, Look it up, Understand.
- After the canvas, the architecture every app shares: per platform (backend, web, mobile) its layers from where a
  call enters to what it reaches; a layer says what it does, the rule the compiler checks (N0301, N0302) and its file.
- The playground is removed: the architecture's layers show each layer's real file.
- The agents' section explains each kind: what it solves, what you get and how it works step by step, the files of
  the example that make it (the agent with its tools and its controller; the graph with its state), the request that
  tries it and the three steps that build it.
- The home page no longer ends with "Yours, and complete": it said nothing the rest of the page does not.
- Gemini CLI is among the agents: the lead's logos, the canvas, the agents' section, the MCP server's page and the
  demonstration's MCP clients (the set-up writes it in `~/.gemini/settings.json`).
- The home page shows how the pieces fit (the canvas) right under the lead, before the playground.
- Faster: the motion is CSS (`motion` removed, the bundle 157 → 128 kB gzipped).
- Found by search engines and AI models: every page and screen has a plain copy under `/static/` (description, Open
  Graph, JSON-LD), the sitemap lists only addresses that answer 200, `robots.txt` names the AI crawlers, and
  `llms.txt` says what Nuclear is for and links the plain home, tools and platforms.
- The demonstration's Devices draws the todos app as Material 3 does: a coloured bar with the progress, a form that
  adds a todo, filters with their counts and a coloured list; the app scales with the phone or the tablet.
- The agents' section says Nuclear is made for agents and MCP servers, on LangChain, LangGraph and FastMCP (MCP with
  the fastapi dialect). HTTP Connections in the demonstration opens the MCP inspector; the editor no longer shows a
  line that is not valid Nuclear.
- "Write the idea. Leave the rest." is now "Agents and MCP servers, in a few lines": a tab for tools, an agent, a
  graph and an MCP server, each with its plugin, its `nuclear make` and its code from the backend's examples.
- The home page again, the most important first and always dark: the syntax at the top (the playground under the
  install line), the extension to try, any library of a target from real uses of the tree, each tool of the extension
  beside its panel, how the pieces fit as a canvas of nodes and animated wires, and the tools around the language. The
  blocks that repeated the playground's code are gone, and the experimental tools are not shown.
- The extension's demonstration is VS Code as it shows the extension: the activity bar, the Nuclear side bar with the
  strip the extension draws, each tool's page in its editor tab (HTTP Connections' request and answer, Monitor's console
  and measurements, Environments' table, the settings' sections) and the editor's status bar.
- A new home page: the install line per system, a playground with six samples and their real output, a diagram of how
  Nuclear and Synapsis fit, and the extension's interface to try, tool by tool.
- The site in Spanish, with a switch in the top bar; the documentation stays in English.
- A button to copy every block of code and every command, also in the documentation.
- A page for Monitor and one for Environments. A tool's page shows its part of the extension instead of screenshots.
- First public version.
- Deploy to GitHub Pages (`nuclearlang.github.io`) from CI, with the SPA `404.html` fallback.
- The AI menu has the MCP server's page (`docs/ai/mcp`); the Synapsis menu gets the generators' guide by its pattern.
- The AI menu starts with the set-up of the AI services (`docs/ai/setup`).
