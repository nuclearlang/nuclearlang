// A screen drawn as a wireframe from the views its `build` nests (model.ts `drawn`): each view by what its name says it
// is (a text, a button, a field, a list…), the same for a widget of the phone and an element of the web. A view that
// opens another screen has the wire's end on it, as a prototype's hotspot.
import { Handle, Position } from '@xyflow/react';
import { createContext, ReactNode, useContext } from 'react';
import { Diagram, Drawn, opensOf } from './model';

export interface ScreenCtx { d: Diagram; go: (screen: string) => void; pick: (at: string, state: string) => void }
export const Screen = createContext<ScreenCtx | null>(null);

/** What a view is, by its name (`ListView.builder`, `h1`, `TextButton`). */
export function lookOf(name: string): string {
  const n = name.split('.')[0].toLowerCase();
  if (/statebuilder$|^blocbuilder$/.test(n)) return 'states';
  if (/scaffold$/.test(n)) return 'page';
  if (/appbar$|^header$/.test(n)) return 'bar';
  if (/^h[1-3]$/.test(n)) return 'title';
  if (/^(a|link)$/.test(n)) return 'link';
  if (/button|submit$|chip$|^inkwell$|^gesturedetector$/.test(n)) return 'button';
  if (/field|input|textarea|select$|dropdown|searchbox|^(switch|checkbox|slider|radio)/.test(n)) return 'field';
  if (/^icon/.test(n)) return 'icon';
  if (/image|^img$|avatar|^svg$|picture|video|canvas|chart|map$/.test(n)) return 'image';
  if (/progress|loader|spinner|skeleton/.test(n)) return 'wait';
  if (/^(listview|gridview|ul|ol|table|list|grid)$/.test(n)) return 'list';
  if (/tile$|^li$|card$|^article$|^tr$/.test(n)) return 'item';
  if (/^(row|nav|wrap|tabbar|bottomnavigationbar)$/.test(n)) return 'row';
  if (/^(divider|hr)$/.test(n)) return 'rule';
  if (/^(sizedbox|spacer|br)$/.test(n)) return 'gap';
  if (/^(text|p|span|small|strong|b|em|label|h[4-6]|richtext|selectabletext|td|th|code|pre)$/.test(n)) return 'text';
  return 'box';
}

export function Wire({ n }: { n: Drawn }): ReactNode {
  const ctx = useContext(Screen)!;
  const look = lookOf(n.view.name), text = n.view.text;
  const to = opensOf(ctx.d, n.view);
  const kids = (list = n.children) => list.map((c) => <Wire key={c.at} n={c} />);
  const inSlot = (...slots: string[]) => n.children.filter((c) => slots.includes(c.view.slot));
  const words = text ? <span className="wf-t">{text}</span> : null;
  let body: ReactNode;
  switch (look) {
    case 'states':
      body = (
        <>
          {n.states.length > 1 ? (
            <div className="wf-states nodrag">
              {n.states.map((s) => <button key={s} className={s === n.state ? 'on' : ''} aria-pressed={s === n.state} onClick={(e) => { e.stopPropagation(); ctx.pick(n.at, s); }}>{s}</button>)}
            </div>
          ) : null}
          {kids()}
        </>
      );
      break;
    case 'page': {
      const top = inSlot('appBar'), low = inSlot('bottomNavigationBar', 'bottomSheet'), fab = inSlot('floatingActionButton');
      body = <>{kids(top)}<div className="wf-body">{kids(n.children.filter((c) => ![...top, ...low, ...fab].includes(c)))}</div>{fab.length ? <div className="wf-fab">{kids(fab)}</div> : null}{kids(low)}</>;
      break;
    }
    case 'bar': {
      const end = inSlot('actions', 'trailing');
      body = <>{words}{kids(n.children.filter((c) => !end.includes(c)))}{end.length ? <span className="wf-end">{kids(end)}</span> : null}</>;
      break;
    }
    case 'list':
      // the row of a list is one in the code and many on the screen
      body = <>{words}{kids()}{n.children.length ? <><i className="wf-more" /><i className="wf-more" /></> : null}</>;
      break;
    case 'icon':
      body = <span className="wf-ic" title={text}>{/add|plus/i.test(text) ? '+' : '◇'}</span>;
      break;
    case 'image':
      body = <span className="wf-im" />;
      break;
    case 'wait':
      body = <span className="wf-wait" />;
      break;
    case 'field':
      body = <><span className="wf-t">{text || n.view.name}</span>{kids()}</>;
      break;
    case 'rule':
    case 'gap':
      body = null;
      break;
    default:
      body = <>{words}{kids()}</>;
      if (look === 'button' && !text && !n.children.length) body = <span className="wf-t">{n.view.name}</span>;
  }
  // a piece of the app drawn elsewhere (the layout every screen shares): its name, over what this screen puts in it
  if (look === 'box' && n.view.node && n.children.every((c) => !c.at.includes('+', n.at.length))) body = <><span className="wf-name">{n.view.name}</span>{words}{kids()}</>;
  // a box that would show nothing says what it is
  if (look === 'box' && !text && !n.children.length) body = <span className="wf-name">{n.view.name}</span>;
  if (!to.length) return <div className={`wf wf-${look}`} title={n.view.node || n.view.name}>{body}</div>;
  return (
    <div className={`wf wf-${look} wf-go nodrag`} role="button" tabIndex={0} title={'→ ' + to.join(', ')} onClick={(e) => { e.stopPropagation(); ctx.go(to[0]); }} onKeyDown={(e) => { if (e.key === 'Enter') { e.stopPropagation(); ctx.go(to[0]); } }}>
      {body}
      <Handle type="source" id={n.at} position={Position.Right} />
    </div>
  );
}
