// The project diagram read: the text the transpiler writes (`.nuclear/diagram.nucd`, its rules in
// nuclearlang/docs/07-reference/diagram.md) as pieces and links, the C4 levels a project needs, and what each level
// shows. No `vscode`, no DOM: the page, the website and the tests use the same.

export interface View { name: string; slot: string; text: string; node: string; on: string; opens: string[]; calls: string[]; look: Record<string, string>; children: View[] }
export interface Method { name: string; line: number; end: number; sign: string; route: string; text: string; views: View[] }
export interface Field { name: string; type: string; line: number; text: string; param: boolean }
export interface Piece {
  id: string;
  /** The name as the code writes it (`id` carries its file when two share the name). */
  name: string;
  kind: string;
  group: string;
  file: string;
  line: number;
  end: number;
  route: string;
  /** The piece that frames the screen (its tabs), and the tab the screen is. */
  shell: string;
  tab: number;
  text: string;
  fields: Field[];
  methods: Method[];
}
export interface Group { name: string; folder: boolean; pieces: Piece[] }
export interface System { id: string; name: string; kind: string; at: string; text: string }
export interface Link { from: string; fromMember: string; to: string; toMember: string; kind: string; text: string }
export interface Diagram { app: string; platform: string; groups: Group[]; pieces: Map<string, Piece>; systems: Map<string, System>; links: Link[] }

/** The words of a line: `name`, `key=value`, `"text"`; a value may be quoted (`sign="(id: int) Task"`), as JSON. */
function words(line: string): string[] {
  return line.match(/(?:[^\s"=]+=)?"(?:[^"\\]|\\.)*"|\S+/g) ?? [];
}
const plain = (w: string) => {
  if (!w.startsWith('"')) return w;
  try {
    return String(JSON.parse(w));
  } catch {
    return w;
  }
};

/** `color:#A3F400;fontSize:36`. */
const pairs = (look = '') => Object.fromEntries(look.split(';').filter(Boolean).map((p) => [p.slice(0, p.indexOf(':')), p.slice(p.indexOf(':') + 1)]));

/** Reads the text. A keyword or a key it does not know is skipped, so a newer compiler's file still draws; a text that
 * is not a diagram gives `null`. */
export function parse(source: string): Diagram | null {
  const lines = source.split(/\r?\n/);
  if (!/^diagram \d+/.test(lines[0] ?? '')) return null;
  const d: Diagram = { app: '', platform: '', groups: [], pieces: new Map(), systems: new Map(), links: [] };
  const raw: { from: string; to: string; kind: string; text: string }[] = [];
  let group: Group | undefined, piece: Piece | undefined, method: Method | undefined;
  let open: { depth: number; view: View }[] = [];
  for (const line of lines.slice(1)) {
    if (!line.trim()) continue;
    const depth = line.length - line.trimStart().length;
    const all = words(line);
    const at: Record<string, string> = {};
    let text = '';
    for (const w of all.slice(2)) {
      const m = /^([a-z]+)=([\s\S]*)$/.exec(w);
      if (m) at[m[1]] = plain(m[2]);
      else if (w.startsWith('"')) text = plain(w);
    }
    const name = plain(all[1] ?? '');
    const num = (k: string) => Number(at[k] ?? 0) || 0;
    const list = (k: string) => (at[k] ? at[k].split(',') : []);
    switch (all[0]) {
      case 'app':
        d.app = name;
        d.platform = at.platform ?? '';
        break;
      case 'component':
      case 'folder':
        d.groups.push((group = { name, folder: all[0] === 'folder', pieces: [] }));
        break;
      case 'node':
        if (!group) break;
        piece = { id: name, name: name.slice(name.lastIndexOf(':') + 1), kind: at.kind ?? '', group: group.name, file: at.file ?? '', line: num('line'), end: num('end'), route: at.route ?? '', shell: at.shell ?? '', tab: num('tab'), text, fields: [], methods: [] };
        group.pieces.push(piece);
        d.pieces.set(name, piece);
        break;
      case 'param':
      case 'field':
        piece?.fields.push({ name, type: at.type ?? '', line: num('line'), text, param: all[0] === 'param' });
        break;
      case 'method':
        piece?.methods.push((method = { name, line: num('line'), end: num('end'), sign: at.sign ?? '', route: at.route ?? '', text, views: [] }));
        open = [];
        break;
      case 'view': {
        const view: View = { name, slot: at.slot ?? '', text, node: at.node ?? '', on: at.on ?? '', opens: list('opens'), calls: list('calls'), look: pairs(at.look), children: [] };
        while (open.length && open[open.length - 1].depth >= depth) open.pop();
        (open.length ? open[open.length - 1].view.children : method?.views)?.push(view);
        open.push({ depth, view });
        break;
      }
      case 'system':
        d.systems.set(name, { id: name, name: name.replace(':', ' · '), kind: at.kind ?? '', at: at.at ?? '', text });
        break;
      case 'link':
        // link <from> -> <to> <kind> ["text"]
        if (all[2] === '->') raw.push({ from: name, to: plain(all[3] ?? ''), kind: all[4] ?? '', text: all[5] ? plain(all[5]) : '' });
        break;
    }
  }
  const has = (id: string) => d.pieces.has(id) || d.systems.has(id);
  /** `Tasks.list`: the piece and its member (an id may hold a dot of its own: its file's). */
  const split = (end: string): [string, string] | null => {
    if (has(end)) return [end, ''];
    const dot = end.lastIndexOf('.');
    return dot > 0 && has(end.slice(0, dot)) ? [end.slice(0, dot), end.slice(dot + 1)] : null;
  };
  for (const r of raw) {
    const from = split(r.from), to = split(r.to);
    if (from && to && from[0] !== to[0]) d.links.push({ from: from[0], fromMember: from[1], to: to[0], toMember: to[1], kind: r.kind, text: r.text });
  }
  return d;
}

/** What only carries data: shown apart, its links only when asked. */
export const isData = (p?: Piece) => !!p && ['model', 'entity', 'event', 'statemodel', 'form', 'state'].includes(p.kind);
/** What a kind is for: its colour and its place when nothing links it. */
export function roleOf(kind: string): 'enter' | 'view' | 'door' | 'logic' | 'data' | 'ai' | 'other' {
  if (['controller', 'mcp', 'listener'].includes(kind)) return 'enter';
  if (['stateless', 'stateful', 'component', 'statemanager', 'formmanager'].includes(kind)) return 'view';
  if (kind === 'appcomponent') return 'door';
  if (['usecase', 'service', 'aggregate', 'guard', 'function'].includes(kind)) return 'logic';
  if (['repository', 'entity', 'model', 'statemodel', 'form', 'event', 'state', 'converter', 'remote'].includes(kind)) return 'data';
  if (['agent', 'graph', 'tools', 'flow', 'chat', 'knowledge'].includes(kind)) return 'ai';
  return 'other';
}

// ---------- the levels ----------

export type Level = 'screens' | 'context' | 'app' | 'group' | 'code';
export interface Place { level: Level; group?: string; piece?: string }

/** The groups the app's level draws: a folder that only configures or starts the app says nothing there. */
export function shownGroups(d: Diagram): Group[] {
  if (!d.platform) return d.groups;
  return d.groups.filter((g) => !g.folder || (g.name !== '.' && g.pieces.some((p) => p.kind !== 'appConfig' && p.kind !== 'config')));
}
export const screensOf = (d: Diagram): Piece[] => [...d.pieces.values()].filter((p) => p.route);

/** The levels above a piece this project needs, the widest first. C4 has four; one that would show a single box says
 * nothing: the context (the app as one box) is for an app of several groups with something outside, the app's level (its
 * groups) for one with several groups or something outside. */
export function levelsOf(d: Diagram): Level[] {
  const many = shownGroups(d).length > 1, outside = d.systems.size > 0;
  return [...(screensOf(d).length ? (['screens'] as Level[]) : []), ...(many && outside ? (['context'] as Level[]) : []), ...(many || outside ? (['app'] as Level[]) : [])];
}
export function home(d: Diagram): Place {
  const [first] = levelsOf(d);
  return first ? { level: first } : { level: 'group', group: d.groups[0]?.name };
}
/** One level up, or `null` at the top (the screens and the blocks each have their own top). */
export function up(d: Diagram, p: Place): Place | null {
  if (p.level === 'code') return { level: 'group', group: p.group, piece: p.piece };
  const above = levelsOf(d).filter((l) => l !== 'screens');
  if (p.level === 'group') return above.length ? { level: 'app', group: p.group } : null;
  return p.level === 'app' && above[0] === 'context' ? { level: 'context' } : null;
}
/** Where a file of the project is in the diagram: the piece of `line`, else the file's first; its screen among the
 * screens, any other piece inside its group. */
export function locate(d: Diagram, file: string, line = 0): Place | null {
  const all = [...d.pieces.values()].filter((p) => p.file === file);
  const p = all.find((x) => line >= x.line && line <= x.end) ?? all.find((x) => x.route) ?? all[0];
  return p ? (p.route ? { level: 'screens', piece: p.id } : { level: 'group', group: p.group, piece: p.id }) : null;
}

// ---------- what a level shows ----------

export interface Box { id: string; as: 'app' | 'group' | 'piece' | 'system' | 'near' | 'code'; }
export interface Wire { from: string; to: string; kind: string; label: string; count: number; data: boolean }
export interface Scene { boxes: Box[]; wires: Wire[] }

/** Links joined by the pair of boxes they join, their members as the label. */
function join(links: Link[], boxOf: (id: string) => string | null, d: Diagram): Wire[] {
  const all = new Map<string, Wire & { names: Set<string>; kinds: Set<string> }>();
  for (const l of links) {
    const from = boxOf(l.from), to = boxOf(l.to);
    if (!from || !to || from === to) continue;
    const data = l.kind === 'data', key = `${from}>${to}>${data}`;
    const w = all.get(key) ?? { from, to, kind: l.kind, label: '', count: 0, data, names: new Set<string>(), kinds: new Set<string>() };
    w.count++;
    w.kinds.add(l.kind);
    if (l.text) w.names.add(l.text);
    // every use case has one `exec`: it says nothing
    else if (l.toMember && l.toMember !== 'exec') w.names.add(l.toMember);
    all.set(key, w);
  }
  return [...all.values()].map(({ names, kinds, ...w }) => {
    const list = [...names];
    const system = d.systems.has(w.from) || d.systems.has(w.to);
    const kind = kinds.size === 1 ? w.kind : 'calls';
    return { ...w, kind, label: system || !list.length ? '' : list.length > 2 ? `${list.slice(0, 2).join(', ')} +${list.length - 2}` : list.join(', ') };
  });
}

/** The boxes and the wires of a level (not of the screens nor the code, which draw their own). */
export function sceneOf(d: Diagram, p: Place, withData = false): Scene {
  const links = d.links.filter((l) => l.kind !== 'configures');
  const systems = [...d.systems.values()];
  if (p.level === 'context') {
    const wires = join(links, (id) => (d.systems.has(id) ? id : 'app:'), d);
    const used = new Set(wires.flatMap((w) => [w.from, w.to]));
    // a connection nothing uses by its name yet is still the app's
    for (const s of systems) if (!used.has(s.id)) wires.push({ from: 'app:', to: s.id, kind: 'uses', label: '', count: 1, data: false });
    return { boxes: [{ id: 'app:', as: 'app' }, ...systems.map((s) => ({ id: s.id, as: 'system' as const }))], wires };
  }
  if (p.level === 'app') {
    const groups = shownGroups(d), shown = new Set(groups.map((g) => g.name));
    const boxOf = (id: string) => (d.systems.has(id) ? id : shown.has(d.pieces.get(id)!.group) ? 'group:' + d.pieces.get(id)!.group : null);
    const wires = join(links.filter((l) => l.kind !== 'data'), boxOf, d);
    const used = new Set(wires.flatMap((w) => [w.from, w.to]));
    return { boxes: [...groups.map((g) => ({ id: 'group:' + g.name, as: 'group' as const })), ...systems.filter((s) => used.has(s.id)).map((s) => ({ id: s.id, as: 'system' as const }))], wires };
  }
  const group = d.groups.find((g) => g.name === p.group) ?? d.groups[0];
  const mine = new Set((group?.pieces ?? []).filter((x) => withData || !isData(x) || x.id === p.piece).map((x) => x.id));
  const config = group?.pieces.some((x) => x.kind === 'appConfig' || x.kind === 'config');
  const near = new Set<string>();
  const touching = (config ? d.links : links).filter((l) => {
    const a = mine.has(l.from), b = mine.has(l.to);
    if (!a && !b) return false;
    // the data of another group stays there; what it carries here is drawn only when asked
    if (l.kind === 'data') return a && b;
    if (!a) near.add(l.from);
    if (!b) near.add(l.to);
    return true;
  });
  return {
    boxes: [...[...mine].map((id) => ({ id, as: 'piece' as const })), ...[...near].map((id) => ({ id, as: d.systems.has(id) ? ('system' as const) : ('near' as const) }))],
    wires: join(touching, (id) => (mine.has(id) || near.has(id) ? id : null), d),
  };
}

/** What a piece touches, by the other end: who comes to it (`in`) and what it goes to (`out`), with the members. */
export function around(d: Diagram, id: string): { in: Map<string, Link[]>; out: Map<string, Link[]> } {
  const sides = { in: new Map<string, Link[]>(), out: new Map<string, Link[]>() };
  for (const l of d.links) {
    const side = l.to === id ? sides.in : l.from === id ? sides.out : null;
    const other = l.to === id ? l.from : l.to;
    side?.set(other, [...(side.get(other) ?? []), l]);
  }
  return sides;
}

/** The pieces most screens draw (the site's layout, its header): each screen shows them by name, so that what is seen of
 * a screen is its own. */
const shared = new WeakMap<Diagram, Set<string>>();
function sharedOf(d: Diagram): Set<string> {
  const had = shared.get(d);
  if (had) return had;
  const count = new Map<string, number>(), screens = screensOf(d);
  for (const s of screens) {
    const seen = new Set<string>([s.id]);
    const walk = (views: View[]) => views.forEach((v) => {
      const p = v.node && !seen.has(v.node) ? d.pieces.get(v.node) : undefined;
      if (p) seen.add(p.id), p.methods.filter((m) => m.name === 'build').forEach((m) => walk(m.views));
      walk(v.children);
    });
    s.methods.forEach((m) => walk(m.views));
    seen.forEach((id) => id !== s.id && count.set(id, (count.get(id) ?? 0) + 1));
  }
  const all = new Set([...count].filter(([, n]) => n >= 3 && n > screens.length / 2).map(([id]) => id));
  shared.set(d, all);
  return all;
}

/** What the views of a piece draw, its own views opened in place (`node=`), at most `max` of them; of the states of a
 * builder (`loading`, `full`, `error`) the picked one, else the one that draws the most. */
export interface Drawn { view: View; at: string; children: Drawn[]; states: string[]; state: string }
export function drawn(d: Diagram, piece: Piece, picked: Record<string, string> = {}, max = 90): Drawn[] {
  let left = max;
  const size = (v: View): number => 1 + v.children.reduce((n, c) => n + size(c), 0);
  const inside = (p: Piece) => p.methods.find((m) => m.name === 'build')?.views ?? [];
  const walk = (views: View[], path: string, seen: string[]): Drawn[] =>
    views.flatMap((view, i) => {
      if (left <= 0) return [];
      left--;
      const at = path + '/' + i;
      const own = view.node && !seen.includes(view.node) && !sharedOf(d).has(view.node) ? d.pieces.get(view.node) : undefined;
      // what comes after a splash is a screen of its own
      let children = view.name === 'SplashScreen' ? view.children.filter((c) => c.slot !== 'next') : view.children;
      let states: string[] = [], state = '';
      if (/StateBuilder$|^BlocBuilder$|^GlobalEvents$/.test(view.name)) {
        states = [...new Set(children.map((c) => c.slot).filter(Boolean))];
        const weight = (s: string) => (s === 'loading' || s === 'error' ? 0 : 100) + children.filter((c) => c.slot === s).reduce((n, c) => n + size(c), 0);
        state = states.includes(picked[at]) ? picked[at] : [...states].sort((a, b) => weight(b) - weight(a))[0] ?? '';
        children = children.filter((c) => c.slot === state);
      }
      return [{ view, at, states, state, children: [...(own ? walk(inside(own), at + '+', [...seen, own.id]) : []), ...walk(children, at, seen)] }];
    });
  return walk(inside(piece), '', [piece.id]);
}

// ---------- the values only the running app knows ----------

const PEOPLE = ['Ana Torres', 'Luis Rojas', 'Marta Gil', 'Juan Vega', 'Sara Paz', 'Leo Cruz'];
const spaced = (name: string) => name.replace(/([a-z\d])([A-Z])/g, '$1 $2').replace(/_/g, ' ').toLowerCase();
const titled = (name: string) => spaced(name).replace(/^./, (c) => c.toUpperCase());

/** An example of what `expr` gives in the row `row` of `screen` (`items[index].name` → `Character 1`): by the type of
 * its field in the models of the screen's component, else by its name. */
function example(d: Diagram, screen: Piece, expr: string, row: number): string {
  const quoted = /["']([^"']+)["']/.exec(expr);
  if (quoted) return quoted[1];
  const path = expr.replace(/\[[^\]]*\]|\([^)]*\)|[!?]/g, '').split('.').map((x) => x.trim());
  const name = path[path.length - 1], owner = path[path.length - 2] ?? '', n = row + 1;
  if (!/^\w+$/.test(name)) return '…';
  if (name === 'length') return '3';
  const models = [...d.pieces.values()].filter((p) => ['model', 'entity', 'form'].includes(p.kind) && p.fields.some((f) => f.name === name));
  // `todo.title` by its name; `items[index].title` by what the screen's component keeps in its states
  const kept = [...d.pieces.values()].filter((p) => p.kind === 'statemodel' && p.group === screen.group).flatMap((p) => p.fields.map((f) => f.type.replace(/\W+$/, '')));
  const model = owner ? (models.find((p) => p.name.toLowerCase() === owner.toLowerCase()) ?? models.find((p) => kept.includes(p.name)) ?? models.find((p) => p.group === screen.group)) : undefined;
  const type = (model?.fields.find((f) => f.name === name)?.type ?? '').replace('?', '');
  const options = [...d.pieces.values()].find((p) => p.name === type && p.kind === 'enum')?.fields;
  if (options?.length) return titled(options[row % options.length].name);
  if (/^bool/.test(type)) return row % 2 ? 'No' : 'Yes';
  if (/message|error/i.test(name)) return 'Something went wrong';
  if (/mail/i.test(name)) return 'ana@example.com';
  if (/phone/i.test(name)) return '555 010 20' + n;
  if (/price|total|amount|cost|balance/i.test(name)) return (n * 12 + 0.9).toFixed(2);
  if (/date|time$|[a-z]At$/.test(name) || /date/i.test(type)) return `${n + 11} Dec`;
  if (/^(int|double|float|number|decimal)/.test(type) || /^(id|page|index|count|quantity|priority|number|age|stock)$|Id$|Count$/.test(name)) return String(n);
  if (/url|link|image|avatar|photo/i.test(name)) return 'example.com';
  if (/description|body|content|summary|text/i.test(name)) return 'A few words about it, as the app shows them.';
  if (/^(auth|user|session|profile|member|author|customer|person|contact|account|me)$/i.test(owner) && /name/i.test(name)) return PEOPLE[row % PEOPLE.length];
  if (/^(name|title|label)$/i.test(name)) return `${model ? titled(model.name) : owner.length > 2 ? titled(owner.replace(/s$/, '')) : 'Item'} ${n}`;
  return name.length < 3 ? `Item ${n}` : titled(name);
}
/** A text of a view as its reader would see it: the values of the code (`{todo.title}`) given an example. */
export const sample = (d: Diagram, screen: Piece, text: string, row = 0) => text.replace(/\{([^{}]+)\}/g, (_, e: string) => example(d, screen, e, row));

/** The screens a view opens, its own or by a method it calls (`onClick = () => enter()`, `enter` opens Home). */
export function opensOf(d: Diagram, v: View): string[] {
  const by = v.calls.flatMap((c) => {
    const dot = c.lastIndexOf('.'), id = c.slice(0, dot), member = c.slice(dot + 1);
    return d.links.filter((l) => l.kind === 'opens' && l.from === id && l.fromMember === member).map((l) => l.to);
  });
  return [...new Set([...v.opens, ...by])];
}

// ---------- where each box goes ----------

export interface Size { w: number; h: number }
export interface Spot { x: number; y: number }

/** Columns from left to right: each box after the ones that lead to it (a link back is left out of the count), each
 * column ordered by where its links come from; a long one is split so the level stays wide, not endless. */
export function layout(boxes: string[], wires: { from: string; to: string }[], size: (id: string) => Size, gap = { x: 110, y: 26 }, tall = 1500): Map<string, Spot> {
  const known = new Set(boxes);
  const out = new Map<string, string[]>(boxes.map((b) => [b, []]));
  const into = new Map<string, string[]>(boxes.map((b) => [b, []]));
  // a cycle is cut at the link that closes it
  const state = new Map<string, 1 | 2>();
  const next = new Map<string, string[]>(boxes.map((b) => [b, wires.filter((w) => w.from === b && known.has(w.to) && w.to !== b).map((w) => w.to)]));
  const starts = [...boxes].sort((a, b) => Number(wires.some((w) => w.to === a)) - Number(wires.some((w) => w.to === b)));
  const order: string[] = [];
  const visit = (b: string) => {
    state.set(b, 1);
    for (const t of new Set(next.get(b))) {
      if (state.get(t) === 1) continue;
      out.get(b)!.push(t);
      into.get(t)!.push(b);
      if (!state.has(t)) visit(t);
    }
    state.set(b, 2);
    order.unshift(b);
  };
  starts.forEach((b) => state.has(b) || visit(b));
  const column = new Map<string, number>(boxes.map((b) => [b, 0]));
  for (const b of order) for (const t of out.get(b)!) column.set(t, Math.max(column.get(t)!, column.get(b)! + 1));
  const columns: string[][] = [];
  for (const b of boxes) (columns[column.get(b)!] ??= []).push(b);

  const spots = new Map<string, Spot>();
  let x = 0;
  for (const col of columns.filter(Boolean)) {
    const middle = (b: string) => {
      const from = into.get(b)!.filter((f) => spots.has(f));
      return from.length ? from.reduce((n, f) => n + spots.get(f)!.y + size(f).h / 2, 0) / from.length : 0;
    };
    const sorted = col.map((b, i) => ({ b, m: middle(b), i })).sort((p, q) => p.m - q.m || p.i - q.i).map((p) => p.b);
    const total = sorted.reduce((n, b) => n + size(b).h + gap.y, 0);
    const parts = Math.max(1, Math.ceil(total / tall)), each = Math.ceil(sorted.length / parts);
    for (let k = 0; k < sorted.length; k += each) {
      const part = sorted.slice(k, k + each);
      let y = -part.reduce((n, b) => n + size(b).h + gap.y, -gap.y) / 2;
      for (const b of part) {
        spots.set(b, { x, y });
        y += size(b).h + gap.y;
      }
      x += Math.max(...part.map((b) => size(b).w)) + (k + each < sorted.length ? 30 : gap.x);
    }
  }
  return spots;
}
