// A screen drawn as the app shows it, from the views its `build` nests (model.ts `drawn`): each view by what its name
// says it is (a text, a button, a field, a list…), with the look the compiler wrote of it (look.ts) and an example where
// only the running app has the value. The same for a widget of the phone and an element of the web. A view that opens
// another screen has the wire's end on it, as a prototype's hotspot.
import { Handle, Position } from '@xyflow/react';
import { createContext, CSSProperties, ReactNode, useContext } from 'react';
import { colorOf, cssOf, iconPath, px } from './look';
import { Diagram, Drawn, opensOf, Piece, sample } from './model';

/** `back`: another screen opens this one, so its bar has the way back. */
export interface ScreenCtx { d: Diagram; screen: Piece; back: boolean; go: (screen: string) => void }
export const Screen = createContext<ScreenCtx | null>(null);

/** What a view is, by its name (`ListView.builder`, `h1`, `TextButton`). */
export function lookOf(name: string): string {
  const n = name.split('.')[0].toLowerCase();
  if (/statebuilder$|^blocbuilder$|^globalevents$/.test(n)) return 'states';
  if (/scaffold$/.test(n)) return 'page';
  if (/^(navigationbar|bottomnavigationbar|cupertinotabbar)$/.test(n)) return 'tabs';
  if (/appbar$|navigationbar$|^header$/.test(n)) return 'bar';
  if (/^h[1-3]$/.test(n)) return 'title';
  if (/^(a|link)$/.test(n)) return 'link';
  if (/^(inkwell|gesturedetector)$/.test(n)) return 'box';
  if (/^floatingactionbutton$/.test(n)) return 'fab';
  if (/^(iconbutton|backbutton|closebutton)$/.test(n)) return 'iconbutton';
  if (/button|submit$/.test(n)) return 'button';
  if (/chip$/.test(n)) return 'chip';
  if (/^(form)?(switch|checkbox|radio)/.test(n)) return 'check';
  if (/field|input|textarea|select$|dropdown|searchbox|^(slider)/.test(n)) return 'field';
  if (/^icon/.test(n)) return 'icon';
  if (/avatar/.test(n)) return 'avatar';
  if (/painter$/.test(n)) return 'paint';
  if (/image|^img$|^svg|picture|video|canvas|chart|map$/.test(n)) return 'image';
  if (/progress|loader|spinner|skeleton/.test(n)) return 'wait';
  if (/^(listview|gridview|ul|ol|table|list|grid)$/.test(n)) return 'list';
  if (/tile$|^li$|^tr$/.test(n)) return 'item';
  if (/card$|^article$/.test(n)) return 'card';
  if (/^(row|nav|wrap|tabbar)$/.test(n)) return 'row';
  if (/^column$/.test(n)) return 'column';
  if (/^(center|align)$/.test(n)) return 'center';
  if (/^(expanded|flexible|spacer)$/.test(n)) return 'rest';
  if (/^stack$/.test(n)) return 'stack';
  if (/^(divider|hr)$/.test(n)) return 'rule';
  if (/^(sizedbox|br)$/.test(n)) return 'gap';
  if (/^(text|p|span|small|strong|b|em|label|h[4-6]|richtext|selectabletext|td|th|code|pre)$/.test(n)) return 'text';
  return 'box';
}

/** What takes the height it is offered; a row, a text or a button keeps its own. */
const FILLS = ['box', 'page', 'states', 'column', 'center', 'stack', 'list', 'gap'];

export const Glyph = ({ of, size = 24 }: { of: string; size?: number | string }) => (
  <svg className="wf-ic" viewBox="0 0 24 24" style={{ width: size, height: size }} aria-hidden="true"><path d={iconPath(of)} /></svg>
);

/** The tabs at the bottom: the app's own bar, or the one of the piece that frames the screen. */
export function Tabs({ n, on, go }: { n: Drawn; on?: number; go?: (i: number) => void }) {
  const { d, screen } = useContext(Screen)!;
  const items = n.children.filter((c) => c.view.slot === 'destinations' || c.view.slot === 'items');
  const now = on ?? (Number(n.view.look.selectedIndex) || 0);
  return (
    <div className="wf wf-tabs" style={cssOf(n.view.look)}>
      {items.map((c, i) => (
        <button key={c.at} className={'nodrag' + (i === now ? ' on' : '')} onClick={(e) => { if (go) e.stopPropagation(), go(i); }}>
          <span><Glyph of={c.children.find((x) => x.view.slot === 'icon')?.view.text ?? ''} /></span>{sample(d, screen, c.view.text)}
        </button>
      ))}
    </div>
  );
}

/** `fill`: it takes what is left of the screen's height, as the only thing in it. `given`: what the piece it is part of
 * received (`{size}`). `row`: its place in a list drawn several times. */
export function Wire({ n, fill = false, given = {}, row = 0 }: { n: Drawn; fill?: boolean; given?: Record<string, string>; row?: number }): ReactNode {
  const ctx = useContext(Screen)!;
  // a piece of the app is what its own `build` draws, whatever it is called (`CharacterTile`)
  const own = n.children.some((c) => c.at.startsWith(n.at + '+')), name = n.view.name;
  const kind = own ? 'box' : lookOf(name);
  const look = Object.fromEntries(Object.entries(n.view.look).map(([k, v]) => [k, v.replace(/^\{(\w+)\}$/, (all, p: string) => given[p] ?? all)]));
  const said = (t: string) => sample(ctx.d, ctx.screen, t, row);
  const text = said(n.view.text);
  const to = opensOf(ctx.d, n.view);
  const inner = n.view.node ? look : given;
  const kids = (list = n.children, grow = false, at = row) => list.map((c) => <Wire key={c.at} n={c} fill={grow} given={inner} row={at} />);
  const inSlot = (...slots: string[]) => n.children.filter((c) => slots.includes(c.view.slot));
  const rest = (...parts: Drawn[][]) => n.children.filter((c) => !parts.some((p) => p.includes(c)));
  const words = text ? <span className="wf-t">{text}</span> : null;
  let css: CSSProperties = cssOf(look, ['text', 'title', 'link'].includes(kind));
  let extra = '';
  let body: ReactNode;
  switch (kind) {
    case 'states':
      body = kids(undefined, fill);
      break;
    case 'page': {
      const top = inSlot('appBar'), low = inSlot('bottomNavigationBar', 'bottomSheet'), fab = inSlot('floatingActionButton'), side = inSlot('drawer', 'endDrawer');
      body = <>{kids(top)}<div className="wf-body">{kids(rest(top, low, fab, side), true)}{fab.length ? <div className="wf-corner">{kids(fab)}</div> : null}</div>{kids(low)}</>;
      break;
    }
    case 'tabs':
      return <Tabs n={n} />;
    case 'bar': {
      const end = inSlot('actions', 'trailing'), start = inSlot('leading'), low = inSlot('bottom');
      const mobile = ctx.d.platform !== 'web';
      if (look.centerTitle === 'true') extra = ' middle';
      css.background = colorOf(look.backgroundColor);
      body = (
        <>
          {start.length ? kids(start) : mobile && ctx.back ? <Glyph of="arrow_back" /> : null}
          <div className="wf-bar-t">{words}{kids(rest(end, start, low))}</div>
          {end.length ? <span className="wf-end">{kids(end)}</span> : null}
        </>
      );
      break;
    }
    case 'list': {
      // one row in the code is many on the screen: the one a builder makes, or the only one, when it reads a value
      const reads = (c: Drawn): boolean => /\{(?!Icons)/.test(c.view.text) || c.children.some(reads);
      const [first] = n.children;
      const many = n.children.length === 1 && (/builder$|separated$/.test(name) || reads(first)) ? Math.min(Number(look.itemCount) || 6, 6) : 1;
      const grid = /^grid/i.test(name);
      if (look.scrollDirection === 'horizontal') extra = ' wide';
      if (grid) css = { ...css, display: 'grid', gridTemplateColumns: `repeat(${Number(look.crossAxisCount) || 2}, 1fr)`, gap: px(look.mainAxisSpacing ?? look.spacing) ?? '8px' };
      body = <>{words}{many > 1 ? Array.from({ length: many }, (_, i) => <Wire key={i} n={first} given={inner} row={row + i} />) : kids()}</>;
      break;
    }
    case 'item': {
      const start = inSlot('leading'), end = inSlot('trailing');
      body = <>{kids(start)}<div className="wf-item-t">{words}{kids(rest(start, end))}</div>{end.length ? <span className="wf-end">{kids(end)}</span> : null}</>;
      break;
    }
    case 'icon':
      css = { color: colorOf(look.color) };
      body = <Glyph of={n.view.text || name} size={px(look.size) ?? 24} />;
      break;
    case 'iconbutton':
      css = { color: colorOf(look.color) };
      body = n.children.length ? kids() : <Glyph of={/^back/i.test(name) ? 'arrow_back' : /^close/i.test(name) ? 'close' : n.view.text} />;
      break;
    case 'fab':
      css.backgroundColor = colorOf(look.backgroundColor);
      extra = name.endsWith('.extended') ? ' long' : '';
      body = <>{kids(inSlot('icon'))}{words}{kids(rest(inSlot('icon')))}</>;
      break;
    case 'avatar':
      if (Number(look.radius)) css = { ...css, width: Number(look.radius) * 2, height: Number(look.radius) * 2 };
      body = words ?? (n.children.some((c) => lookOf(c.view.name) !== 'image') ? kids() : <Glyph of="person" />);
      break;
    case 'image':
      if (!px(look.height)) css.minHeight = look.width && px(look.width) !== '100%' ? px(look.width) : 140;
      body = n.children.length ? kids() : <Glyph of="image" size={32} />;
      if (/^custompaint$|canvas/i.test(name) || n.children.length) extra = ' bare', delete css.minHeight;
      break;
    case 'paint':
      css = { color: colorOf(look.color) ?? 'var(--a-p)' };
      body = <svg viewBox="0 0 100 100" aria-hidden="true"><circle cx="50" cy="50" r="46" /><circle cx="50" cy="50" r="27" strokeDasharray="28.3 28.3" /><circle cx="50" cy="50" r="3" /></svg>;
      break;
    case 'wait':
      extra = /linear/i.test(name) ? ' line' : '';
      css = {};
      body = null;
      break;
    case 'check':
      extra = /switch/i.test(name) ? ' switch' : /radio/i.test(name) ? ' radio' : '';
      body = <>{said(look.label ?? '') || !n.children.length ? null : kids()}<i className={look.value === 'false' ? '' : 'on'} /><span className="wf-t">{said(look.label ?? '') || text}</span></>;
      break;
    case 'field': {
      const label = said(look.label ?? look.labelText ?? ''), hint = said(look.hint ?? look.hintText ?? look.placeholder ?? (label ? '' : text.replace(/^./, (c) => c.toUpperCase())));
      if (/Outline/.test(look.border ?? '') || ctx.d.platform === 'web') extra = ' outline';
      // the look of its decoration is the field's own line and fill, not a box's
      css = Number(look.maxLines) > 1 ? { minHeight: Number(look.maxLines) * 24 + 16 } : {};
      body = <>{look.prefixIcon ? <Glyph of={look.prefixIcon} /> : null}<span className="wf-t">{label || hint || ' '}</span>{look.obscureText === 'true' ? <span className="wf-dots">••••••</span> : null}{look.suffixIcon ? <Glyph of={look.suffixIcon} /> : null}</>;
      break;
    }
    case 'button':
      extra = /text|cupertino/i.test(name) ? ' plain' : /outlined/i.test(name) ? ' outlined' : /elevated/i.test(name) ? ' raised' : '';
      css.backgroundColor = colorOf(look.backgroundColor);
      body = <>{words}{kids()}{!text && !n.children.length ? <span className="wf-t">{name}</span> : null}</>;
      break;
    case 'rule':
      css = {};
      body = null;
      break;
    case 'stack':
      body = n.children.map((c) => <div key={c.at} className="wf-layer"><Wire n={c} fill given={inner} row={row} /></div>);
      break;
    case 'row':
      if (/^wrap/i.test(name)) extra = ' wrap';
      body = <>{words}{kids()}</>;
      break;
    case 'column':
      body = <>{words}{kids()}</>;
      break;
    case 'center':
      body = <>{words}{kids()}</>;
      break;
    default:
      body = <>{words}{kids(undefined, fill || kind === 'rest')}</>;
  }
  // a piece of the app drawn elsewhere (the layout every screen shares): its name, over what this screen puts in it
  if (kind === 'box' && n.view.node && !own) body = <><span className="wf-name">{name}</span>{words}{kids()}</>;
  // a box that would show nothing says what it is, unless it is a shape
  if (kind === 'box' && !text && !n.children.length && !css.height && !css.backgroundColor) body = <span className="wf-name">{name}</span>;
  const all = `wf wf-${kind}${extra}${(fill && FILLS.includes(kind)) || kind === 'rest' ? ' fill' : ''}`;
  if (!to.length) return <div className={all} style={css} title={n.view.node || name}>{body}</div>;
  return (
    <div className={all + ' wf-go nodrag'} style={css} role="button" tabIndex={0} title={'→ ' + to.join(', ')} onClick={(e) => { e.stopPropagation(); ctx.go(to[0]); }} onKeyDown={(e) => { if (e.key === 'Enter') { e.stopPropagation(); ctx.go(to[0]); } }}>
      {body}
      {row === 0 ? <Handle type="source" id={n.at} position={Position.Right} /> : null}
    </div>
  );
}
