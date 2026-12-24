// The diagram of a project, drawn from the text the transpiler leaves (React Flow), read only: the screens of an app as a
// prototype with its flows, and its blocks as C4 levels that open one into the other: the context, the app's components,
// the pieces of one, the code of a piece. Zooming into a box goes inside it, zooming out goes back up. The page owns
// the file and the editor (props); this file only draws and reports. No `vscode` import: the website uses it too.
import { memo, useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { createRoot, Root } from 'react-dom/client';
import {
  Background, BackgroundVariant, BaseEdge, Controls, Edge, EdgeLabelRenderer, EdgeProps, getBezierPath, Handle, MarkerType, MiniMap, Node, NodeChange,
  NodeProps, Position, ReactFlow, ReactFlowProvider, useNodesInitialized, useReactFlow, useUpdateNodeInternals,
} from '@xyflow/react';
import '@xyflow/react/dist/style.css';
import './viewer.css';
import { highlight } from '../../nuclear-playground/src/highlight';
import { around, Diagram, Drawn, drawn, home, isData, layout, levelsOf, Link, locate, opensOf, parse, Piece, Place, roleOf, sceneOf, screensOf, shownGroups, Size, System, up } from './model';
import type { Page, Parts } from './export';
import { themeOf } from './look';
import { lookOf, Screen, Tabs, Wire as Wireframe } from './screen';

export interface DiagramProps {
  /** The text of `.nuclear/diagram.nucd`. */
  text: string;
  t: (key: string, ...args: unknown[]) => string;
  /** Where to go: a file chosen outside (the explorer, the editor); `seq` tells the same file asked again. */
  focus?: { file: string; line?: number; seq: number };
  /** The code of a file of the project, or `null` when it cannot be read. */
  codeOf: (file: string) => Promise<string | null>;
  onOpen?: (file: string, line: number) => void;
  onSelect?: (file: string) => void;
  /** On a page that scrolls: the wheel zooms only after a click inside. */
  embedded?: boolean;
  /** Its own list of the project's files (where there is no explorer beside it). */
  files?: boolean;
  /** Keeps a file made here (a picture, slides); without it the browser downloads it. */
  onSave?: (name: string, data: Uint8Array) => void;
  /** What a page that works alone is made of; without it that format is not offered. */
  page?: () => Promise<Parts>;
}

/** What the boxes ask of the diagram. */
interface Hands {
  d: Diagram;
  t: DiagramProps['t'];
  enter: (id: string) => void;
  go: (place: Place) => void;
  open?: DiagramProps['onOpen'];
}
type Data<T> = T & { hands: Hands; dim: boolean; on: boolean };

const ICONS: Record<string, string> = {
  person: '<circle cx="12" cy="8" r="3.6"/><path d="M5 20a7 7 0 0 1 14 0"/>',
  database: '<ellipse cx="12" cy="6" rx="7" ry="2.8"/><path d="M5 6v12c0 1.6 3.1 2.8 7 2.8s7-1.2 7-2.8V6M5 12c0 1.6 3.1 2.8 7 2.8s7-1.2 7-2.8"/>',
  api: '<circle cx="12" cy="12" r="8"/><ellipse cx="12" cy="12" rx="3.4" ry="8"/><path d="M4 12h16"/>',
  model: '<path d="M12 4l1.8 5.2L19 11l-5.2 1.8L12 18l-1.8-5.2L5 11l5.2-1.8z"/><path d="M18.5 16.5v4M16.5 18.5h4"/>',
  queue: '<rect x="3.5" y="6" width="5" height="12" rx="1"/><rect x="10" y="6" width="5" height="12" rx="1"/><path d="M17.5 12H21M19 9.5l2.5 2.5-2.5 2.5"/>',
  enter: '<path d="M10 4h8a1.5 1.5 0 0 1 1.5 1.5v13A1.5 1.5 0 0 1 18 20h-8M4 12h10M10.5 8.5 14 12l-3.5 3.5"/>',
  view: '<rect x="4" y="4.5" width="16" height="15" rx="2"/><path d="M4 9h16M8 13h8M8 16h5"/>',
  door: '<path d="M12 3.5 19.5 7.5v9L12 20.5 4.5 16.5v-9z"/><path d="M4.5 7.5 12 11.5l7.5-4M12 11.5v9"/>',
  logic: '<path d="M8.5 4C5 4 7.5 11 4 12c3.5 1 1 8 4.5 8M15.5 4c3.5 0 1 7 4.5 8-3.5 1-1 8-4.5 8"/>',
  data: '<rect x="4" y="5" width="16" height="14" rx="1.5"/><path d="M4 10h16M10 10v9"/>',
  other: '<rect x="5" y="5" width="14" height="14" rx="2"/>',
};
ICONS.ai = ICONS.model;
ICONS.cache = ICONS.storage = ICONS.database;
ICONS.socket = ICONS.queue;
const Icon = ({ of }: { of: string }) => <svg className="nd-ico" viewBox="0 0 24 24" aria-hidden="true" dangerouslySetInnerHTML={{ __html: ICONS[of] ?? ICONS.other }} />;
const Ends = () => <><Handle type="target" position={Position.Left} /><Handle type="source" position={Position.Right} /></>;
const cls = (base: string, d: { dim: boolean; on: boolean }) => base + (d.dim ? ' dim' : '') + (d.on ? ' on' : '');
const Inside = ({ id, hands }: { id: string; hands: Hands }) => (
  <button className="nd-in-btn nodrag" title={hands.t('inside')} aria-label={hands.t('inside')} onClick={(e) => { e.stopPropagation(); hands.enter(id); }}>⤢</button>
);
const groupName = (hands: Hands, name: string) => (name === '.' ? hands.d.app : name);

// ---------- the boxes ----------

const AppBox = memo(({ data }: NodeProps<Node<Data<{ id: string }>>>) => {
  const { d, t } = data.hands;
  return (
    <div className={cls('nd-card nd-app', data)}>
      <Ends />
      <div className="nd-kind">{t('kind.app')}{d.platform ? ' · ' + d.platform : ''}</div>
      <div className="nd-name big">{d.app}</div>
      <div className="nd-sub">{t('parts', shownGroups(d).length, d.pieces.size)}</div>
      <Inside id="app:" hands={data.hands} />
    </div>
  );
});

const GroupBox = memo(({ data }: NodeProps<Node<Data<{ id: string }>>>) => {
  const g = data.hands.d.groups.find((x) => 'group:' + x.name === data.id)!;
  const door = g.pieces.find((p) => p.kind === 'appcomponent');
  const counts = new Map<string, number>();
  g.pieces.forEach((p) => counts.set(p.kind, (counts.get(p.kind) ?? 0) + 1));
  return (
    <div className={cls('nd-card nd-group', data)}>
      <Ends />
      <div className="nd-kind">{data.hands.t(g.folder ? 'kind.folder' : 'kind.component')}</div>
      <div className="nd-name big">{groupName(data.hands, g.name)}</div>
      {door?.text ? <p>{door.text}</p> : null}
      <div className="nd-chips">{[...counts].sort((a, b) => b[1] - a[1]).slice(0, 6).map(([k, n]) => <span key={k} className={'r-' + roleOf(k)}>{n} {k}</span>)}</div>
      <Inside id={data.id} hands={data.hands} />
    </div>
  );
});

/** A page this narrow (viewer.css has the same width) puts the chosen piece's card at the bottom. */
const NARROW = '(max-width: 720px)';

const PieceBox = memo(({ data }: NodeProps<Node<Data<{ id: string; near: boolean }>>>) => {
  const { hands, near } = data;
  const p = hands.d.pieces.get(data.id)!;
  const rows = isData(p) ? p.fields.map((f) => ({ key: f.name, tag: '', name: f.name, rest: f.type })) : p.methods.filter((m) => m.name !== 'build').map((m) => ({ key: m.name + m.line, tag: m.route.split(' ')[0], name: m.route.split(' ')[1] ?? m.name, rest: '' }));
  const many = near ? 0 : 6;
  return (
    <div className={cls(`nd-card nd-piece r-${roleOf(p.kind)}${near ? ' near' : ''}`, data)}>
      <Ends />
      <div className="nd-kind"><Icon of={roleOf(p.kind)} />{p.kind}{near ? <em> · {groupName(hands, p.group)}</em> : null}</div>
      <div className="nd-name">{p.name}</div>
      {p.route ? <code>{p.route}</code> : null}
      {!near && p.text ? <p>{p.text}</p> : null}
      {many && rows.length && !(rows.length === 1 && rows[0].name === 'exec') ? (
        <ul>
          {rows.slice(0, many).map((r) => <li key={r.key}>{r.tag ? <b className={'v-' + r.tag.toLowerCase()}>{r.tag}</b> : null}<span>{r.name}</span>{r.rest ? <i>{r.rest}</i> : null}</li>)}
          {rows.length > many ? <li className="nd-sub">+{rows.length - many}</li> : null}
        </ul>
      ) : null}
      <Inside id={data.id} hands={hands} />
    </div>
  );
});

const SystemBox = memo(({ data }: NodeProps<Node<Data<{ id: string }>>>) => {
  const s = data.hands.d.systems.get(data.id) as System;
  return (
    <div className={cls(`nd-card nd-system k-${s.kind}`, data)}>
      <Ends />
      <Icon of={s.kind} />
      <div className="nd-name">{s.kind === 'person' || s.id === 'device' ? data.hands.t('system.' + s.id) : s.name}</div>
      <div className="nd-kind">{data.hands.t('kind.' + s.kind)}</div>
      {s.at ? <code>{s.at.replace(/^https?:\/\//, '')}</code> : null}
    </div>
  );
});

const LINE = 18;
const CodeBox = memo(({ data }: NodeProps<Node<Data<{ id: string; code: string | null | undefined; ends: { left: number[]; right: number[] } }>>>) => {
  const { hands, code, ends } = data;
  const p = hands.d.pieces.get(data.id)!;
  const lines = useMemo(() => (code ? highlight(code).split('\n').slice(p.line - 1, p.end) : []), [code, p]);
  const top = (line: number) => line * LINE + LINE / 2;
  // its wires leave from lines that are there only once the code is read
  const measure = useUpdateNodeInternals();
  useEffect(() => measure(data.id), [measure, data.id, lines, ends]);
  return (
    <div className={`nd-card nd-code r-${roleOf(p.kind)}`}>
      <div className="nd-code-head"><Icon of={roleOf(p.kind)} /><span className="nd-kind">{p.kind}</span><b>{p.name}</b><small>{p.file}:{p.line}</small></div>
      <div className="nd-lines">
        {lines.length ? <pre>{lines.map((l, i) => <div key={i}><i>{p.line + i}</i><span dangerouslySetInnerHTML={{ __html: l || ' ' }} /></div>)}</pre>
          : <pre className="nd-sub">{hands.t(code === undefined ? 'reading' : 'noCode', p.file)}</pre>}
        {ends.left.map((l) => <Handle key={'l' + l} id={'l' + l} type="target" position={Position.Left} style={{ top: top(l) }} />)}
        {ends.right.map((l) => <Handle key={'r' + l} id={'r' + l} type="source" position={Position.Right} style={{ top: top(l) }} />)}
      </div>
    </div>
  );
});

/** Every state builder of a screen with more than one state: the switches over it. */
const statesOf = (tree: Drawn[]): Drawn[] => tree.flatMap((n) => [...(n.states.length > 1 ? [n] : []), ...statesOf(n.children)]);

const Frame = memo(({ data }: NodeProps<Node<Data<{ id: string; tree: Drawn[]; pick: (at: string, s: string) => void }>>>) => {
  const { hands } = data, { d } = hands;
  const p = d.pieces.get(data.id)!;
  const go = useCallback((screen: string) => hands.go({ level: 'screens', piece: screen }), [hands]);
  const back = !p.shell && p.route !== '/' && d.links.some((l) => l.kind === 'opens' && l.to === p.id && l.from !== 'user');
  const ctx = useMemo(() => ({ d, screen: p, back, go }), [d, p, back, go]);
  const theme = useMemo(() => themeOf(d), [d]);
  // the tabs of the piece that frames it, each one the screen it opens
  const shell = d.pieces.get(p.shell);
  const bar = useMemo(() => {
    const find = (all: Drawn[]): Drawn | undefined => all.find((n) => lookOf(n.view.name) === 'tabs') ?? all.map((n) => find(n.children)).find(Boolean);
    return shell && find(drawn(d, shell));
  }, [d, shell]);
  const web = d.platform === 'web';
  return (
    <div className={cls('nd-screen' + (web ? ' web' : ''), data)}>
      <div className="nd-screen-head"><b>{p.name}</b><code>{p.route}</code><Inside id={data.id} hands={hands} /></div>
      {statesOf(data.tree).map((n) => (
        <div key={n.at} className="nd-states nodrag" role="group" aria-label={hands.t('states')}>
          {n.states.map((s) => <button key={s} className={s === n.state ? 'on' : ''} aria-pressed={s === n.state} onClick={(e) => { e.stopPropagation(); data.pick(n.at, s); }}>{s}</button>)}
        </div>
      ))}
      <div className="nd-frame">
        <Ends />
        <div className="nd-device">
          {web ? <div className="nd-address"><i /><i /><i /><span>{p.route}</span></div> : null}
          <Screen.Provider value={ctx}>
            <div className="nd-app-in" style={theme}>
              {data.tree.length ? data.tree.map((n) => <Wireframe key={n.at} n={n} fill={!web} />) : <span className="wf-name">{p.name}</span>}
              {bar ? <Tabs n={bar} on={p.tab} go={(i) => { const to = screensOf(d).find((x) => x.shell === p.shell && x.tab === i); if (to) go(to.id); }} /> : null}
            </div>
          </Screen.Provider>
        </div>
      </div>
    </div>
  );
});

type WireData = { label: string; kind: string; count: number; dim: boolean; on: boolean; via?: number };
function WireLine(p: EdgeProps<Edge<WireData>>) {
  const d = p.data!;
  let [path, x, y] = getBezierPath(p);
  if (d.via !== undefined) {
    // around the boxes in between: out to the height `via`, along it, and in
    const { sourceX: sx, sourceY: sy, targetX: tx, targetY: ty } = p, flat = tx > sx ? 100 : 0, bend = tx > sx ? 50 : 60;
    path = `M${sx},${sy} C${sx + bend},${sy} ${sx + bend},${d.via} ${sx + flat},${d.via} L${tx - flat},${d.via} C${tx - bend},${d.via} ${tx - bend},${ty} ${tx},${ty}`;
    [x, y] = [(p.sourceX + p.targetX) / 2, d.via];
  }
  const mark = cls('nd-wire w-' + d.kind, d);
  return (
    <>
      <BaseEdge id={p.id} path={path} className={mark} markerEnd={p.markerEnd} />
      {d.on ? <circle className="nd-dot" r={3.5}><animateMotion dur="1.8s" repeatCount="indefinite" path={path} /></circle> : null}
      {d.label && !d.dim ? <EdgeLabelRenderer><span className={'nd-label' + (d.on ? ' on' : '')} style={{ transform: `translate(-50%, -50%) translate(${x}px, ${y}px)` }}>{d.label}</span></EdgeLabelRenderer> : null}
    </>
  );
}

// `part`, not `group`: React Flow styles that name itself
const nodeTypes = { app: AppBox, part: GroupBox, piece: PieceBox, system: SystemBox, code: CodeBox, screen: Frame };
const edgeTypes = { wire: WireLine };
/** The height a wire must pass at to go around the boxes between its two ends, when a straight one would hide behind them. */
function viaOf(from: string, to: string, spots: Map<string, { x: number; y: number }>, size: (id: string) => Size): number | undefined {
  const a = spots.get(from), b = spots.get(to);
  if (!a || !b) return undefined;
  const sx = a.x + size(from).w, sy = a.y + size(from).h / 2, tx = b.x, ty = b.y + size(to).h / 2;
  const back = tx < sx, left = Math.min(sx, tx), right = Math.max(sx, tx);
  let top = Infinity, bottom = -Infinity;
  for (const [id, s] of spots) {
    const { w, h } = size(id);
    if (!back && (id === from || id === to)) continue;
    if (s.x + w <= left || s.x >= right) {
      // a wire that goes back also leaves its own two boxes
      if (!back || (id !== from && id !== to)) continue;
    }
    const at = tx === sx ? sy : sy + ((ty - sy) * Math.min(1, Math.max(0, (s.x + w / 2 - sx) / (tx - sx))));
    if (at < s.y - 6 || at > s.y + h + 6) continue;
    top = Math.min(top, s.y);
    bottom = Math.max(bottom, s.y + h);
  }
  if (top === Infinity) return undefined;
  const middle = (sy + ty) / 2;
  // a way back goes under, so it is told from the way there
  return !back && middle - top < bottom - middle ? top - 26 : bottom + (back ? 44 : 26);
}

/** A box's size until React Flow has measured it. */
const guess = (type: string): Size => (type === 'screen' ? { w: 262, h: 600 } : type === 'code' ? { w: 560, h: 300 } : type === 'system' ? { w: 150, h: 110 } : { w: 230, h: 110 });

/** What tells a level from another: the same one is not framed again. */
const levelKey = (p: Place) => `${p.level}|${p.level === 'group' ? p.group : p.level === 'code' ? p.piece : ''}`;

interface Drawing { nodes: { id: string; type: keyof typeof nodeTypes; data: Record<string, unknown> }[]; wires: { id: string; from: string; to: string; out?: string; into?: string; kind: string; label: string; count: number }[] }

/** The screens and the flows between them: a wire leaves the very view that opens the other screen. */
function screensDrawing(d: Diagram, picked: Record<string, Record<string, string>>, pick: (screen: string, at: string, s: string) => void): Drawing {
  const screens = screensOf(d), out: Drawing = { nodes: [], wires: [] };
  const shown = new Set(screens.map((s) => s.id));
  const wire = (from: string, to: string, handle: string | undefined, kind: string) => {
    const id = `${from}>${handle ?? ''}>${to}`;
    if (shown.has(to) && from !== to && !out.wires.some((w) => w.id === id)) out.wires.push({ id, from, to, out: handle, kind, label: '', count: 1 });
  };
  for (const s of screens) {
    const tree = drawn(d, s, picked[s.id]);
    out.nodes.push({ id: s.id, type: 'screen', data: { id: s.id, tree, pick: (at: string, state: string) => pick(s.id, at, state) } });
    const inside = new Set([s.id]), reached = new Set<string>();
    const walk = (list: Drawn[]) => list.forEach((n) => {
      if (n.view.node) inside.add(n.view.node);
      opensOf(d, n.view).forEach((to) => (reached.add(to), wire(s.id, to, n.at, 'opens')));
      walk(n.children);
    });
    walk(tree);
    // what it opens by itself (a visitor sent to the log-in) or by its manager: from the frame
    const hands = new Set(d.links.filter((l) => inside.has(l.from) && ['uses', 'calls'].includes(l.kind) && roleOf(d.pieces.get(l.to)?.kind ?? '') === 'view').map((l) => l.to));
    for (const l of d.links) if (l.kind === 'opens' && !reached.has(l.to) && (inside.has(l.from) || (hands.has(l.from) && !shown.has(l.from)))) wire(s.id, l.to, undefined, 'sends');
  }
  if (d.systems.has('user')) {
    out.nodes.push({ id: 'user', type: 'system', data: { id: 'user' } });
    d.links.filter((l) => l.from === 'user').forEach((l) => wire('user', l.to, undefined, 'opens'));
  }
  return out;
}

/** The code of a piece: who comes to it on the left, what it goes to on the right, each wire on its own line. */
function codeDrawing(d: Diagram, piece: Piece, code: string | null | undefined): Drawing {
  const sides = around(d, piece.id), out: Drawing = { nodes: [], wires: [] };
  const text = (code ?? '').split('\n').slice(piece.line - 1, piece.end);
  const row = (member: string) => Math.max(0, (piece.methods.find((m) => m.name === member)?.line ?? piece.line) - piece.line);
  const ends = { left: new Set<number>(), right: new Set<number>() };
  const lineOf = (l: Link) => {
    const m = piece.methods.find((x) => x.name === l.fromMember);
    const from = m ? m.line - piece.line : 0, to = m ? m.end - piece.line : text.length - 1;
    const other = d.pieces.get(l.to)?.name ?? l.to;
    const word = l.kind === 'publishes' ? 'publish(' : l.toMember ? '.' + l.toMember : other;
    for (let i = from; i <= to; i++) if (text[i]?.includes(word)) return i;
    return from;
  };
  const box = (id: string) => ({ id, type: d.systems.has(id) ? ('system' as const) : ('piece' as const), data: { id, near: true } });
  for (const [id, links] of sides.in) {
    // what is on both sides is drawn once, on the right
    if (sides.out.has(id)) continue;
    out.nodes.push(box(id));
    for (const l of links) {
      const at = row(l.toMember), key = `${id}>${at}`;
      ends.left.add(at);
      if (!out.wires.some((w) => w.id === key)) out.wires.push({ id: key, from: id, to: piece.id, into: 'l' + at, kind: l.kind, label: l.fromMember === 'exec' ? '' : l.fromMember, count: 1 });
    }
  }
  for (const [id, links] of sides.out) {
    out.nodes.push(box(id));
    for (const l of links) {
      const at = lineOf(l), key = `${at}>${id}`;
      ends.right.add(at);
      if (!out.wires.some((w) => w.id === key)) out.wires.push({ id: key, from: piece.id, to: id, out: 'r' + at, kind: l.kind, label: l.text || l.toMember, count: 1 });
    }
  }
  out.nodes.push({ id: piece.id, type: 'code', data: { id: piece.id, code, ends: { left: [...ends.left], right: [...ends.right] } } });
  return out;
}

// ---------- the page ----------

function Files({ d, at, go, t }: { d: Diagram; at?: string; go: (file: string) => void; t: DiagramProps['t'] }) {
  const files = [...new Set([...d.pieces.values()].map((p) => p.file))].sort();
  const rows: { path: string; name: string; depth: number; dir: boolean }[] = [];
  files.forEach((f, i) => {
    const parts = f.split('/'), before = (files[i - 1] ?? '').split('/');
    let same = 0;
    while (same < parts.length - 1 && same < before.length - 1 && parts[same] === before[same]) same++;
    for (let k = same; k < parts.length; k++) rows.push({ path: f, name: parts[k], depth: k, dir: k < parts.length - 1 });
  });
  return (
    <nav className="nd-files" aria-label={t('files')}>
      {rows.map((r) => r.dir ? <div key={r.path + r.depth} className="dir" style={{ paddingLeft: 10 + r.depth * 10 }}>{r.name}</div>
        : <button key={r.path} className={r.path === at ? 'on' : ''} style={{ paddingLeft: 10 + r.depth * 10 }} onClick={() => go(r.path)}>{r.name}</button>)}
    </nav>
  );
}

function About({ p, hands, close }: { p: Piece; hands: Hands; close: () => void }) {
  const { d, t } = hands;
  const sides = around(d, p.id);
  const side = (title: string, all: Map<string, Link[]>) => all.size ? (
    <><h4>{title}</h4>{[...all].map(([id, links]) => {
      const x = d.pieces.get(id);
      const label = [...new Set(links.map((l) => (all === sides.out ? l.toMember : l.fromMember)).filter(Boolean))].join(', ');
      return <button key={id} className="nd-row" disabled={!x} onClick={() => x && hands.go({ level: 'group', group: x.group, piece: x.id })}><span className={'nd-pip r-' + roleOf(x?.kind ?? '')} />{x?.name ?? (['user', 'client', 'agent', 'device'].includes(id) ? t('system.' + id) : id)}<i>{label}</i></button>;
    })}</>
  ) : null;
  return (
    <aside className="nd-about">
      <header><span className="nd-kind">{p.kind}</span><button onClick={close} aria-label={t('close')} title={t('close')}>×</button></header>
      <h3>{p.name}</h3>
      {p.text ? <p>{p.text}</p> : null}
      <div className="nd-actions">
        <button className="main" onClick={() => hands.enter(p.id)}>{t('seeCode')}</button>
        {hands.open ? <button onClick={() => hands.open!(p.file, p.line)}>{t('openCode')}</button> : null}
      </div>
      {p.methods.length ? <><h4>{t('methods')}</h4>{p.methods.map((m) => <div key={m.name + m.line} className="nd-sign">{m.route ? <b>{m.route}</b> : null}<code>{m.name}{m.sign}</code></div>)}</> : null}
      {p.fields.length ? <><h4>{t('fields')}</h4>{p.fields.map((f) => <div key={f.name + f.line} className="nd-sign"><code>{f.name}{f.type ? ': ' + f.type : ''}</code></div>)}</> : null}
      {side(t('from'), sides.in)}
      {side(t('to'), sides.out)}
      <small>{p.file}</small>
    </aside>
  );
}

/** A colour of the theme as `#rrggbb`, whatever way it is written. */
function hexOf(color: string): string {
  const g = document.createElement('canvas').getContext('2d', { willReadFrequently: true })!;
  g.fillStyle = color.trim();
  g.fillRect(0, 0, 1, 1);
  return '#' + [...g.getImageData(0, 0, 1, 1).data.slice(0, 3)].map((n) => n.toString(16).padStart(2, '0')).join('');
}

type Maker = typeof import('./export');
const FORMATS = ['png', 'pdf', 'pptx', 'html'] as const;
function Export({ t, making, page, save }: { t: DiagramProps['t']; making: boolean; page: boolean; save: (as: (typeof FORMATS)[number]) => void }) {
  const [open, setOpen] = useState(false), box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const out = (e: Event) => { if (!box.current?.contains(e.target as globalThis.Node)) setOpen(false); };
    // before the diagram's own Escape, which goes up a level
    const esc = (e: KeyboardEvent) => { if (e.key === 'Escape') e.stopImmediatePropagation(), setOpen(false); };
    addEventListener('pointerdown', out, true);
    addEventListener('keydown', esc, true);
    return () => { removeEventListener('pointerdown', out, true); removeEventListener('keydown', esc, true); };
  }, [open]);
  return (
    <div className="nd-export" ref={box}>
      <button className="nd-toggle" aria-expanded={open} disabled={making} onClick={() => setOpen(!open)}>{t(making ? 'exporting' : 'export')}</button>
      {open ? <div className="nd-menu">{FORMATS.filter((f) => f !== 'html' || page).map((f) => <button key={f} onClick={() => { setOpen(false); save(f); }}><b>{t('as.' + f)}</b><small>{t('about.' + f)}</small></button>)}</div> : null}
    </div>
  );
}

function Canvas(props: DiagramProps & { d: Diagram }) {
  const { d, t, focus, codeOf, onOpen, onSelect, embedded } = props;
  const flow = useReactFlow();
  const [place, setPlace] = useState<Place>(() => (focus && locate(d, focus.file, focus.line)) || home(d));
  const [way, setWay] = useState<'in' | 'out' | ''>('');
  const [withData, setWithData] = useState(false);
  const [picked, setPicked] = useState<Record<string, Record<string, string>>>({});
  const [sizes, setSizes] = useState<Record<string, Size>>({});
  const [code, setCode] = useState<{ file: string; text: string | null }>();
  const [live, setLive] = useState(!embedded);
  const [missing, setMissing] = useState('');
  const [making, setMaking] = useState(false);
  const stage = useRef<HTMLDivElement>(null);
  const seen = useRef(focus?.seq);

  const go = useCallback((to: Place, how: 'in' | 'out' | '' = '') => {
    setWay(how);
    setMissing('');
    setPlace(to);
    const p = to.piece ? d.pieces.get(to.piece) : undefined;
    if (p) onSelect?.(p.file);
  }, [d, onSelect]);
  // a file chosen outside; the page keeps where it is when the file is not a piece
  useEffect(() => {
    if (!focus || seen.current === focus.seq) return;
    seen.current = focus.seq;
    const to = locate(d, focus.file, focus.line);
    setWay('');
    if (to) setPlace(to), setMissing('');
    else setMissing(t('notHere', focus.file));
  }, [focus, d, t]);
  // the project changed under the diagram: a place that is gone goes to the nearest one that is there
  const here: Place = useMemo(() => {
    if (place.piece && !d.pieces.has(place.piece)) return place.group && d.groups.some((g) => g.name === place.group) ? { level: 'group', group: place.group } : home(d);
    if (place.level === 'group' && !d.groups.some((g) => g.name === place.group)) return home(d);
    if (place.level === 'screens' && !screensOf(d).length) return home(d);
    return place;
  }, [place, d]);
  const piece = here.piece ? d.pieces.get(here.piece) : undefined;

  const enter = useCallback((id: string) => {
    if (id === 'app:') return go({ level: 'app' }, 'in');
    if (id.startsWith('group:')) return go({ level: 'group', group: id.slice(6) }, 'in');
    const p = d.pieces.get(id);
    if (p) go({ level: 'code', group: p.group, piece: p.id }, 'in');
  }, [d, go]);
  const hands = useMemo<Hands>(() => ({ d, t, enter, go, open: onOpen }), [d, t, enter, go, onOpen]);

  // the code of the piece opened, read again when the project changes
  const wants = here.level === 'code' ? piece?.file : undefined;
  useEffect(() => {
    if (!wants) return;
    let on = true;
    void codeOf(wants).then((text) => on && setCode({ file: wants, text }));
    return () => void (on = false);
  }, [wants, d, codeOf]);

  const pick = useCallback((screen: string, at: string, s: string) => setPicked((old) => ({ ...old, [screen]: { ...old[screen], [at]: s } })), []);
  const drawing = useMemo<Drawing>(() => {
    if (here.level === 'screens') return screensDrawing(d, picked, pick);
    if (here.level === 'code' && piece) return codeDrawing(d, piece, code?.file === piece.file ? code.text : undefined);
    const scene = sceneOf(d, here, withData);
    return {
      nodes: scene.boxes.map((b) => ({ id: b.id, type: b.as === 'near' ? 'piece' : b.as === 'group' ? 'part' : (b.as as 'app' | 'piece' | 'system'), data: { id: b.id, near: b.as === 'near' } })),
      wires: scene.wires.map((w) => ({ id: `${w.from}>${w.to}>${w.data}`, from: w.from, to: w.to, kind: w.kind, label: w.label, count: w.count })),
    };
  }, [d, here, piece, picked, pick, withData, code]);

  const level = levelKey(here);
  const key = (id: string) => level + '#' + id;
  const selected = here.level === 'code' ? undefined : here.level === 'app' && here.group ? 'group:' + here.group : here.piece;
  const { spots, vias } = useMemo(
    () => {
      const type = new Map(drawing.nodes.map((n) => [n.id, n.type]));
      const size = (id: string) => sizes[key(id)] ?? guess(type.get(id)!);
      const spots = layout(drawing.nodes.map((n) => n.id), drawing.wires, size, here.level === 'screens' ? { x: 130, y: 60 } : undefined, here.level === 'code' ? 1e9 : 1500);
      return { spots, vias: new Map(drawing.wires.map((w) => [w.id, viaOf(w.from, w.to, spots, size)])) };
    },
    [drawing, sizes, level],
  );
  const beside = useMemo(() => {
    if (!selected || !drawing.nodes.some((n) => n.id === selected)) return null;
    return new Set([selected, ...drawing.wires.flatMap((w) => (w.from === selected ? [w.to] : w.to === selected ? [w.from] : []))]);
  }, [selected, drawing]);
  const nodes: Node[] = drawing.nodes.map((n) => {
    const size = sizes[key(n.id)];
    return { id: n.id, type: n.type, position: spots.get(n.id) ?? { x: 0, y: 0 }, measured: size ? { width: size.w, height: size.h } : undefined, ariaLabel: d.pieces.get(n.id)?.name ?? n.id, data: { ...n.data, hands, dim: !!beside && !beside.has(n.id), on: n.id === selected } };
  });
  const edges: Edge[] = drawing.wires.map((w) => {
    const on = !!selected && (w.from === selected || w.to === selected);
    return { id: w.id, source: w.from, target: w.to, sourceHandle: w.out, targetHandle: w.into, type: 'wire', zIndex: here.level === 'screens' && w.out ? 1 : 0, markerEnd: { type: MarkerType.ArrowClosed, width: 16, height: 16, color: on ? 'var(--nd-accent)' : 'var(--nd-wire)' }, data: { label: w.label, kind: w.kind, count: w.count, via: vias.get(w.id), on, dim: !!beside && !on } satisfies WireData };
  });
  const onNodesChange = (changes: NodeChange[]) => {
    const grown: Record<string, Size> = {};
    for (const c of changes) if (c.type === 'dimensions' && c.dimensions) grown[key(c.id)] = { w: c.dimensions.width, h: c.dimensions.height };
    if (Object.keys(grown).length) setSizes((old) => ({ ...old, ...grown }));
  };

  // each level is framed once its boxes are measured and placed; a piece chosen outside is brought to the middle
  const ready = useNodesInitialized() && drawing.nodes.every((n) => sizes[key(n.id)]);
  const framed = useRef(''), fit = useRef(1), still = useRef(false);
  const [narrow, setNarrow] = useState(() => matchMedia(NARROW).matches);
  useEffect(() => {
    const m = matchMedia(NARROW), turn = () => setNarrow(m.matches);
    m.addEventListener('change', turn);
    return () => m.removeEventListener('change', turn);
  }, []);
  const target = `${level}|${selected ?? ''}|${narrow}`;
  useEffect(() => {
    if (!ready || framed.current === target) return;
    const sameLevel = framed.current.startsWith(level + '|');
    framed.current = target;
    still.current = true;
    const near = beside && (here.level === 'screens' || drawing.nodes.length > 8) ? [...beside].map((id) => ({ id })) : undefined;
    const only = here.level === 'code' && piece && sizes[key(piece.id)]?.h > 900 ? [{ id: piece.id }] : near;
    // twice: the boxes are on the page at their final place only after the next frame
    requestAnimationFrame(() => requestAnimationFrame(() => {
      // the card of the chosen piece covers the right side; in a narrow page the bottom, with room for the piece alone
      const card = piece && here.level !== 'code';
      const padding = !card ? 0.1 : narrow ? { top: 0.05, bottom: '58%' as const, x: 0.05 } : { top: 0.1, bottom: 0.1, left: 0.06, right: '320px' as const };
      const view = { nodes: card && narrow && beside ? [{ id: piece.id }] : only, padding, minZoom: 0.12, maxZoom: card && narrow ? 0.9 : 1.1 };
      const calm = matchMedia('(prefers-reduced-motion: reduce)').matches;
      const start = way && !sameLevel && !calm ? flow.fitView(view).then(() => flow.zoomTo(flow.getZoom() * (way === 'in' ? 0.72 : 1.3))) : Promise.resolve(true);
      const time = (sameLevel || way) && !calm ? 380 : 0;
      void start.then(() => {
        void flow.fitView({ ...view, duration: time });
        // a time, not the end of the move: a drag stops it, and it would never end
        setTimeout(() => ((fit.current = flow.getZoom()), (still.current = false)), time + 120);
      });
    }));
  }, [ready, target, flow]);

  // ---- the diagram as a file ----
  const tops = levelsOf(d), blocks = tops.filter((l) => l !== 'screens');
  const nameOf = (p: Place) => (p.level === 'code' ? d.pieces.get(p.piece!)!.name : p.level === 'group' ? (p.group === '.' ? t('level.root') : p.group!) : p.level === 'app' ? d.app : t(p.level === 'screens' ? 'screens' : 'level.context'));
  /** The level that is seen, whole, whatever part of it the reader looks at. */
  const whole = (picture: Maker['picture'], back: string) => {
    const b = flow.getNodesBounds(flow.getNodes()), edge = 70;
    return picture(stage.current!.querySelector<HTMLElement>('.react-flow__viewport')!, Math.ceil(b.width + 2 * edge), Math.ceil(b.height + 2 * edge), back, `translate(${edge - b.x}px, ${edge - b.y}px) scale(1)`);
  };
  /** Goes to a level and waits until it is framed. */
  const seenAt = async (p: Place) => {
    go(p);
    for (let i = 0; i < 100; i++) {
      await new Promise((f) => setTimeout(f, 60));
      if (framed.current === `${levelKey(p)}||${narrow}` && !still.current) return;
    }
    throw new Error(nameOf(p));
  };
  const save = async (as: 'png' | 'pdf' | 'pptx' | 'html') => {
    const css = getComputedStyle(stage.current!), paper = { back: hexOf(css.getPropertyValue('--nd-bg')), ink: hexOf(css.getPropertyValue('--nd-fg')), muted: hexOf(css.getPropertyValue('--nd-muted')) };
    const give = (data: Uint8Array) => {
      const name = `${d.app}${as === 'png' ? '-' + nameOf(here) : as === 'html' ? '' : here.level === 'screens' ? '-screens' : here.level === 'code' ? '-' + nameOf(here) : '-architecture'}.${as}`.replace(/[^\w.-]+/g, '-');
      if (props.onSave) return props.onSave(name, data);
      const a = Object.assign(document.createElement('a'), { href: URL.createObjectURL(new Blob([data as BlobPart])), download: name });
      a.click();
      setTimeout(() => URL.revokeObjectURL(a.href), 10000);
    };
    setMaking(true);
    setMissing('');
    const from = here;
    let failed = '';
    try {
      // read only when it is asked: the slides' library is as big as the diagram
      const { bytesOf, pageOf, pdfOf, picture, slidesOf } = await import('./export');
      if (as === 'html') return give(new TextEncoder().encode(pageOf(d.app, document.documentElement.lang, await props.page!())));
      if (as === 'png') return give(bytesOf((await whole(picture, paper.back)).toDataURL('image/png')));
      const pages: Page[] = [], page = async (p: Place) => pages.push({ title: nameOf(p), at: p.level === 'app' ? d.platform : d.app, text: '', list: [], picture: await whole(picture, paper.back), side: false });
      if (here.level === 'code') await page(here);
      else if (here.level === 'screens') {
        // the map of the app, then each screen with what it is and where it goes
        await seenAt({ level: 'screens' });
        await page({ level: 'screens' });
        const { wires } = screensDrawing(d, picked, pick);
        for (const s of screensOf(d)) {
          const el = stage.current!.querySelector<HTMLElement>(`.react-flow__node[data-id="${CSS.escape(s.id)}"]`)!;
          const to = [...new Set(wires.filter((w) => w.from === s.id).map((w) => '→ ' + d.pieces.get(w.to)!.name))];
          pages.push({ title: s.name, at: s.route, text: s.text, list: to, picture: await picture(el, el.offsetWidth + 24, el.offsetHeight + 24, paper.back, 'translate(12px, 12px)'), side: d.platform !== 'web' });
        }
      } else for (const p of [...blocks.map((l): Place => ({ level: l })), ...shownGroups(d).map((g): Place => ({ level: 'group', group: g.name }))]) await seenAt(p), await page(p);
      give(as === 'pdf' ? pdfOf(pages, paper) : await slidesOf(pages, paper, d.app));
    } catch (e) {
      failed = t('notSaved', e instanceof Error ? e.message : String(e));
    } finally {
      if (levelKey(from) !== levelKey(place) || as === 'pdf' || as === 'pptx') setPlace(from);
      setMaking(false);
      setMissing(failed);
    }
  };

  // zooming into a box goes inside it; zooming out past the whole goes up
  const over = useRef<string | undefined>(undefined);
  const parent = up(d, here);
  const onMove = (e: MouseEvent | TouchEvent | null, v: { zoom: number }) => {
    if (!e || still.current || e.type !== 'wheel') return;
    const id = over.current;
    if (v.zoom > Math.max(1.7, fit.current * 1.6) && here.level !== 'code' && id && !d.systems.has(id)) {
      still.current = true;
      enter(id);
    } else if (v.zoom < fit.current * 0.55 && parent) {
      still.current = true;
      go(parent, 'out');
    }
  };

  useEffect(() => {
    const esc = (e: KeyboardEvent) => { if (e.key === 'Escape' && parent) go(parent, 'out'); };
    addEventListener('keydown', esc);
    return () => removeEventListener('keydown', esc);
  });

  const crumb = (label: string, to: Place, on: boolean) => <button key={label + to.level} className={on ? 'here' : ''} aria-current={on} onClick={() => go(to, 'out')}>{label}</button>;
  const inGroup = here.level === 'group' || here.level === 'code';
  const group = here.group ?? d.groups[0]?.name ?? '';
  return (
    <div ref={stage} className={'nd-stage' + (way ? ' go-' + way : '')} onWheelCapture={(e) => { if (still.current) e.stopPropagation(); }} onPointerDown={() => setLive(true)} onPointerLeave={() => embedded && setLive(false)}>
      <div className="nd-bar">
        {tops.includes('screens') ? (
          <div className="nd-tabs" role="tablist">
            <button role="tab" aria-selected={here.level === 'screens'} onClick={() => go({ level: 'screens' })}>{t('screens')}</button>
            <button role="tab" aria-selected={here.level !== 'screens'} onClick={() => here.level === 'screens' && go(blocks[0] ? { level: blocks[0] } : { level: 'group', group })}>{t('blocks')}</button>
          </div>
        ) : null}
        {here.level !== 'screens' ? (
          <div className="nd-crumbs">
            {blocks.includes('context') ? crumb(t('level.context'), { level: 'context' }, here.level === 'context') : null}
            {blocks.includes('app') && here.level !== 'context' ? crumb(d.app, { level: 'app' }, here.level === 'app') : null}
            {inGroup ? crumb(group === '.' ? t('level.root') : group, { level: 'group', group }, here.level === 'group') : null}
            {here.level === 'code' && piece ? crumb(piece.name, here, true) : null}
          </div>
        ) : null}
        <span className="nd-says">{t('says.' + here.level)}</span>
        {here.level === 'group' ? <button className={'nd-toggle' + (withData ? ' on' : '')} aria-pressed={withData} onClick={() => setWithData(!withData)}>{t('data')}</button> : null}
        <Export t={t} making={making} page={!!props.page} save={(as) => void save(as)} />
      </div>
      {missing ? <div className="nd-missing" role="status">{missing}</div> : null}
      <div className="nd-canvas" key={level}>
        <ReactFlow
          nodes={nodes} edges={edges} nodeTypes={nodeTypes} edgeTypes={edgeTypes} onNodesChange={onNodesChange}
          nodesDraggable={false} nodesConnectable={false} edgesFocusable={false} deleteKeyCode={null} zoomOnDoubleClick={false}
          zoomOnScroll={live} preventScrolling={live} minZoom={0.05} maxZoom={2.4} proOptions={{ hideAttribution: true }}
          onMove={onMove}
          onNodeMouseEnter={(_, n) => (over.current = n.id)} onNodeMouseLeave={() => (over.current = undefined)}
          onNodeClick={(_, n) => {
            const p = d.pieces.get(n.id);
            if (n.id.startsWith('group:')) go({ level: 'app', group: n.id.slice(6) });
            else if (p && here.level === 'code') p.id !== here.piece && go({ level: 'code', group: p.group, piece: p.id }, 'in');
            else if (p) go(here.level === 'screens' ? { level: 'screens', piece: p.id } : p.group === here.group ? { level: 'group', group: p.group, piece: p.id } : { level: 'group', group: p.group, piece: p.id });
          }}
          onNodeDoubleClick={(_, n) => { if (here.level !== 'code' && !d.systems.has(n.id)) enter(n.id); }}
          onPaneClick={() => (here.piece || here.level === 'app') && here.level !== 'code' && setPlace({ level: here.level, group: here.level === 'app' ? undefined : here.group })}
        >
          <Background variant={BackgroundVariant.Dots} gap={22} size={1.2} />
          <Controls showInteractive={false} position="bottom-left" />
          {drawing.nodes.length > 8 ? <MiniMap pannable zoomable position="bottom-right" nodeBorderRadius={6} /> : null}
        </ReactFlow>
      </div>
      {piece && here.level !== 'code' ? <About p={piece} hands={hands} close={() => setPlace({ level: here.level, group: here.group })} /> : null}
      {embedded && !live ? <div className="nd-hint">{t('wheel')}</div> : null}
    </div>
  );
}

function Viewer(props: DiagramProps) {
  const d = useMemo(() => parse(props.text), [props.text]);
  const [own, setOwn] = useState<{ file: string; seq: number }>();
  const { onSelect } = props;
  const [at, setAt] = useState('');
  const select = useCallback((file: string) => (setAt(file), onSelect?.(file)), [onSelect]);
  if (!d || !shownGroups(d).length) return <div className="nd-empty">{props.t(d ? 'nothing' : 'unreadable')}</div>;
  return (
    <div className="nd-root">
      {props.files ? <Files d={d} at={at} t={props.t} go={(file) => (setAt(file), setOwn({ file, seq: Date.now() }))} /> : null}
      <ReactFlowProvider><Canvas {...props} d={d} focus={own ?? props.focus} onSelect={select} /></ReactFlowProvider>
    </div>
  );
}

const roots = new WeakMap<HTMLElement, Root>();
/** Draws the diagram in `el`, or draws it again with other props (it stays where the reader was). `key` names the
 * project: another one starts at its own beginning. */
export function render(el: HTMLElement, props: DiagramProps, key = ''): void {
  let root = roots.get(el);
  if (!root) roots.set(el, (root = createRoot(el)));
  root.render(<Viewer key={key} {...props} />);
}

/** Draws the diagram an exported page carries. */
function boot(): void {
  const D = JSON.parse(document.getElementById('data')!.textContent!) as { text: string; code: Record<string, string>; texts: Record<string, string> };
  const t = (key: string, ...args: unknown[]) => (D.texts[key] ?? key).replace(/\{(\d+)\}/g, (_, i) => String(args[i] ?? ''));
  render(document.getElementById('diagram')!, { text: D.text, t, codeOf: async (file) => D.code[file] ?? null, files: true });
}

(window as unknown as { NuclearDiagram: object }).NuclearDiagram = { render, boot };
