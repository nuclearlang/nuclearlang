// How a view looks: the values the compiler wrote of it (`look`) as CSS, the app's colours, and its icons. An app with
// no theme of its own has Material 3's, as Flutter gives it.
import { CSSProperties } from 'react';
import { Diagram, View } from './model';

const LIGHT = { p: '#6750A4', 'on-p': '#FFFFFF', pc: '#EADDFF', 'on-pc': '#21005D', sc: '#E8DEF8', s: '#FEF7FF', s1: '#F7F2FA', s2: '#F3EDF7', on: '#1D1B20', v: '#49454F', ol: '#79747E', ov: '#CAC4D0', err: '#B3261E' };
const DARK = { p: '#D0BCFF', 'on-p': '#381E72', pc: '#4F378B', 'on-pc': '#EADDFF', sc: '#4A4458', s: '#141218', s1: '#1D1B20', s2: '#211F26', on: '#E6E0E9', v: '#CAC4D0', ol: '#938F99', ov: '#49454F', err: '#F2B8B5' };
const WEB = { ...LIGHT, p: '#2563EB', pc: '#DBEAFE', 'on-pc': '#1E3A8A', sc: '#DBEAFE', s: '#FFFFFF', s1: '#FFFFFF', s2: '#F3F4F6', on: '#1F2933', v: '#5B6673', ol: '#B6BEC8', ov: '#DDE2E8' };
/** The names of a theme's colours, as an app reads them. */
const SCHEME: Record<string, string> = {
  primary: 'p', onPrimary: 'on-p', primaryContainer: 'pc', onPrimaryContainer: 'on-pc', secondary: 'v', secondaryContainer: 'sc', surface: 's', background: 's', surfaceContainer: 's2', surfaceContainerLow: 's1',
  surfaceContainerHighest: 's2', surfaceVariant: 's2', onSurface: 'on', onBackground: 'on', onSurfaceVariant: 'v', outline: 'ol', outlineVariant: 'ov', error: 'err', primaryColor: 'p', hintColor: 'v', dividerColor: 'ov',
};
/** Material's colours, their shade 500. */
const COLORS: Record<string, string> = {
  red: '#F44336', pink: '#E91E63', purple: '#9C27B0', deepPurple: '#673AB7', indigo: '#3F51B5', blue: '#2196F3', lightBlue: '#03A9F4', cyan: '#00BCD4', teal: '#009688', green: '#4CAF50', lightGreen: '#8BC34A', lime: '#CDDC39',
  yellow: '#FFEB3B', amber: '#FFC107', orange: '#FF9800', deepOrange: '#FF5722', brown: '#795548', grey: '#9E9E9E', blueGrey: '#607D8B',
  redAccent: '#FF5252', pinkAccent: '#FF4081', purpleAccent: '#E040FB', blueAccent: '#448AFF', greenAccent: '#69F0AE', orangeAccent: '#FFAB40', tealAccent: '#64FFDA', indigoAccent: '#536DFE',
};
const ALPHA: Record<string, number> = { white70: 70, white60: 60, white54: 54, white38: 38, white30: 30, white24: 24, white12: 12, white10: 10, black87: 87, black54: 54, black45: 45, black38: 38, black26: 26, black12: 12 };

export function colorOf(value?: string): string | undefined {
  if (!value || value.startsWith('{')) return undefined;
  const [name, seen] = value.split('/');
  if (seen) return `color-mix(in srgb, ${colorOf(name) ?? 'transparent'} ${Number(seen) * 100}%, transparent)`;
  if (SCHEME[name]) return `var(--a-${SCHEME[name]})`;
  if (ALPHA[name]) return `color-mix(in srgb, ${name.replace(/\d+/, '')} ${ALPHA[name]}%, transparent)`;
  const shade = /^(\D+?)(\d{2,3})$/.exec(name);
  if (shade && COLORS[shade[1]]) {
    // a shade is its colour lighter (50 to 400) or darker (600 to 900)
    const n = Number(shade[2]);
    return n === 500 ? COLORS[shade[1]] : `color-mix(in srgb, ${COLORS[shade[1]]} ${n < 500 ? 12 + n / 5.7 : 100 - (n - 500) / 8}%, ${n < 500 ? 'white' : 'black'})`;
  }
  return COLORS[name] ?? name;
}

/** The colours of the app, by its theme (`MaterialApp(theme = …)`). */
export function themeOf(d: Diagram): CSSProperties {
  const find = (all: View[]): View | undefined => all.find((v) => /^(Material|Cupertino)App/.test(v.name)) ?? all.map((v) => find(v.children)).find(Boolean);
  const own = find([...d.pieces.values()].flatMap((p) => p.methods.flatMap((m) => m.views)))?.look ?? {};
  const base: Record<string, string> = { ...(own.brightness === 'dark' ? DARK : d.platform === 'web' ? WEB : LIGHT) };
  const seed = colorOf(own.seedColor ?? own.colorSchemeSeed ?? own.primarySwatch);
  if (seed) {
    const dark = own.brightness === 'dark', mix = (n: number, to: string) => `color-mix(in srgb, ${seed} ${n}%, ${to})`;
    const paper = dark ? '#121212' : '#ffffff';
    Object.assign(base, { p: dark ? mix(55, 'white') : mix(88, 'black'), 'on-p': dark ? mix(35, 'black') : '#fff', pc: mix(dark ? 45 : 22, paper), 'on-pc': mix(35, dark ? 'white' : 'black'), sc: mix(dark ? 30 : 17, paper), s: mix(3, paper), s1: mix(5, paper), s2: mix(8, paper) });
  }
  for (const [name, value] of Object.entries(own)) if (SCHEME[name]) base[SCHEME[name]] = colorOf(value) ?? base[SCHEME[name]];
  if (own.scaffoldBackgroundColor) base.s = colorOf(own.scaffoldBackgroundColor)!;
  const bar = { 'bar-bg': colorOf(own.appBarBackgroundColor) ?? 'var(--a-s)', 'bar-on': colorOf(own.appBarForegroundColor) ?? 'var(--a-on)' };
  return Object.fromEntries(Object.entries({ ...base, ...bar }).map(([k, v]) => ['--a-' + k, v])) as CSSProperties;
}

const AXIS: Record<string, string> = { start: 'flex-start', end: 'flex-end', center: 'center', stretch: 'stretch', spaceBetween: 'space-between', spaceAround: 'space-around', spaceEvenly: 'space-evenly' };
const WEIGHT: Record<string, string> = { bold: '700', normal: '400' };
/** Material's text styles: their size, line and weight. */
const TYPE: Record<string, [number, number, number]> = {
  displayLarge: [57, 64, 400], displayMedium: [45, 52, 400], displaySmall: [36, 44, 400], headlineLarge: [32, 40, 400], headlineMedium: [28, 36, 400], headlineSmall: [24, 32, 400], titleLarge: [22, 28, 400],
  titleMedium: [16, 24, 500], titleSmall: [14, 20, 500], bodyLarge: [16, 24, 400], bodyMedium: [14, 20, 400], bodySmall: [12, 16, 400], labelLarge: [14, 20, 500], labelMedium: [12, 16, 500], labelSmall: [11, 16, 500],
};
/** `32`, `16 40`, `0 8 0 8` in pixels; `infinity` is all there is. */
export const px = (v?: string) => (!v || !/^-?[\d. ]+$|^infinity$/.test(v) ? undefined : v === 'infinity' ? '100%' : v.trim().split(/\s+/).map((n) => n + 'px').join(' '));

/** The CSS of a view by its look; `text`: its `height` is its line's, not its box's. */
export function cssOf(look: Record<string, string>, text = false): CSSProperties {
  const l = look, css: CSSProperties = {};
  const set = <K extends keyof CSSProperties>(k: K, v: CSSProperties[K] | undefined) => { if (v !== undefined) css[k] = v; };
  const type = TYPE[l.style];
  if (type) [css.fontSize, css.lineHeight, css.fontWeight] = [type[0] + 'px', type[1] + 'px', type[2]];
  set('color', colorOf(text ? l.color : l.foregroundColor));
  set('fontSize', px(l.fontSize));
  set('fontWeight', l.fontWeight && (WEIGHT[l.fontWeight] ?? l.fontWeight.replace('w', '')));
  if (l.fontStyle === 'italic') css.fontStyle = 'italic';
  set('letterSpacing', px(l.letterSpacing));
  if (/^(center|right|left|justify|end|start)$/.test(l.textAlign ?? '')) css.textAlign = l.textAlign as 'center';
  if (l.maxLines && text) Object.assign(css, { display: '-webkit-box', WebkitLineClamp: Number(l.maxLines), WebkitBoxOrient: 'vertical', overflow: 'hidden' });
  if (text) return l.height && Number(l.height) ? { ...css, lineHeight: Number(l.height) } : css;
  set('padding', px(l.padding));
  set('margin', px(l.margin));
  set('width', px(l.width));
  set('height', px(l.height));
  set('maxWidth', px(l.maxWidth));
  set('minHeight', px(l.minHeight));
  set('gap', px(l.spacing));
  set('backgroundColor', colorOf(l.backgroundColor ?? l.color));
  if (l.gradient?.includes(',')) {
    const to: Record<string, string> = { topCenter: 'top', bottomCenter: 'bottom', centerLeft: 'left', centerRight: 'right', topLeft: 'top left', topRight: 'top right', bottomLeft: 'bottom left', bottomRight: 'bottom right' };
    css.backgroundImage = `linear-gradient(to ${to[l.end] ?? 'right'}, ${l.gradient.split(/,(?![^(]*\))/).map((c) => colorOf(c) ?? 'transparent').join(', ')})`;
  }
  if (l.shape === 'circle' || l.shape === 'CircleBorder') css.borderRadius = '50%';
  else set('borderRadius', px(l.borderRadius));
  if (l.borderColor || l.borderWidth) css.border = `${px(l.borderWidth) ?? '1px'} solid ${colorOf(l.borderColor) ?? 'currentColor'}`;
  if (l.shadowColor || Number(l.elevation)) css.boxShadow = l.shadowColor ? `0 0 ${px(l.shadowBlurRadius) ?? '40px'} ${colorOf(l.shadowColor)}` : '0 1px 3px #0005, 0 2px 6px #0002';
  if (AXIS[l.mainAxisAlignment]) css.justifyContent = AXIS[l.mainAxisAlignment];
  if (AXIS[l.crossAxisAlignment]) css.alignItems = AXIS[l.crossAxisAlignment];
  if (/center$/i.test(l.alignment ?? '')) Object.assign(css, { alignItems: 'center', justifyContent: l.alignment === 'center' ? 'center' : l.alignment === 'bottomCenter' ? 'flex-end' : 'flex-start' });
  // the names of CSS a web app writes in `style`
  if (AXIS[l.justifyContent]) css.justifyContent = AXIS[l.justifyContent];
  set('backgroundColor', colorOf(/^[#\w(),. ]+$/.test(l.background ?? '') ? l.background : undefined));
  return css;
}

/** The icons apps use the most, drawn in lines; another one is a plain mark. */
const PATHS: [RegExp, string][] = [
  [/^(add|plus|create)/, 'M12 5v14M5 12h14'], [/^(remove|minus)/, 'M5 12h14'], [/^(close|clear|cancel)/, 'M6 6l12 12M18 6 6 18'], [/^(check|done)/, 'M5 12.5 10 17 19 7'],
  [/^(refresh|sync|replay|autorenew|loop)/, 'M19 12a7 7 0 1 1-2-5l2 2M19 4v5h-5'], [/^search/, 'M10.5 4a6.5 6.5 0 1 0 0 13 6.5 6.5 0 0 0 0-13zM15.5 15.5 20 20'],
  [/^(people|group|supervis)/, 'M9 5a3 3 0 1 0 0 6 3 3 0 0 0 0-6zM3 19a6 6 0 0 1 12 0M16 5.5a3 3 0 0 1 0 5.5M17.5 14a6 6 0 0 1 3.5 5'], [/^(person|account|face|user)/, 'M12 4a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM4.5 20a7.5 7.5 0 0 1 15 0'],
  [/^star|^grade/, 'M12 3.5l2.6 5.4 5.9.8-4.3 4.1 1 5.9L12 16.9l-5.2 2.8 1-5.9L3.5 9.7l5.9-.8z'], [/^(favorite|heart)/, 'M12 20C5 15 3.5 11.5 3.5 9A4.5 4.5 0 0 1 12 7a4.5 4.5 0 0 1 8.5 2c0 2.5-1.5 6-8.5 11z'],
  [/^(home|house)/, 'M4 11 12 4l8 7M6 9.5V20h12V9.5'], [/^(setting|tune)/, 'M4 7h9M17 7h3M4 17h3M11 17h9M15 5v4M9 15v4'], [/^(logout|exit)/, 'M14 4H5v16h9M10 12h11M17.5 8.5 21 12l-3.5 3.5'], [/^login/, 'M10 4h9v16h-9M3 12h11M10.5 8.5 14 12l-3.5 3.5'],
  [/^(arrow_back|chevron_left|navigate_before)/, 'M15 5l-7 7 7 7'], [/^(arrow_forward|chevron_right|navigate_next|keyboard_arrow_right)/, 'M9 5l7 7-7 7'], [/^(menu|list|view_list|format_list)/, 'M4 7h16M4 12h16M4 17h16'], [/^more/, 'M12 5v.01M12 12v.01M12 19v.01'],
  [/^(delete|trash)/, 'M5 7h14M10 4h4M7 7l1 13h8l1-13'], [/^(edit|mode_edit)/, 'M5 19l1-4L16 5l3 3L9 18z'], [/^(shopping|cart|store|local_mall)/, 'M4 5h2l2 10h9l2-7H7M9 19v.01M16 19v.01'], [/^(notification|bell|alarm)/, 'M6 16V11a6 6 0 0 1 12 0v5l1.5 2h-15zM10.5 20.5h3'],
  [/^(mail|email|inbox)/, 'M4 6h16v12H4zM4 7l8 6 8-6'], [/^(phone|call)/, 'M6 4h3l1.5 4-2 1.5a11 11 0 0 0 5 5l1.5-2 4 1.5v3a2 2 0 0 1-2 2A15 15 0 0 1 4 6a2 2 0 0 1 2-2z'], [/^(send|telegram)/, 'M4 12 20 4l-5 16-3.5-6.5z'], [/^(chat|message|comment|forum)/, 'M4 5h16v11H10l-5 4v-4H4z'],
  [/^(camera|photo|image|picture)/, 'M4 6h16v13H4zM4 16l5-5 4 4 3-3 4 4'], [/^(lock|password)/, 'M6 11h12v9H6zM8.5 11V8a3.5 3.5 0 0 1 7 0v3'], [/^(visib|eye|remove_red)/, 'M3 12s3.5-6 9-6 9 6 9 6-3.5 6-9 6-9-6-9-6zM12 9.5a2.5 2.5 0 1 0 0 5 2.5 2.5 0 0 0 0-5z'],
  [/^(calendar|event|date|today)/, 'M5 6h14v14H5zM5 10h14M9 3.5v4M15 3.5v4'], [/^(location|place|map|pin)/, 'M12 21c5-6 6.5-8.5 6.5-11.5a6.5 6.5 0 0 0-13 0C5.5 12.5 7 15 12 21zM12 7.5a2 2 0 1 0 0 4 2 2 0 0 0 0-4z'], [/^(info|help|error|warning)/, 'M12 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16zM12 11v5M12 8v.01'],
  [/^(play)/, 'M8 5v14l11-7z'], [/^(download|save)/, 'M12 4v11M7.5 11l4.5 4.5 4.5-4.5M5 20h14'], [/^(share|ios_share|upload)/, 'M12 15V4M7.5 8 12 3.5 16.5 8M5 12v8h14v-8'], [/^(task|assignment|note|description|article)/, 'M6 4h12v16H6zM9 9h6M9 13h6M9 17h3'],
];
/** The drawing of `{Icons.arrow_back}`, by its name. */
export const iconPath = (text: string) => {
  const name = text.replace(/[{}]/g, '').split('.').pop()!.replace(/([a-z])([A-Z])/g, '$1_$2').toLowerCase();
  return PATHS.find(([re]) => re.test(name))?.[1] ?? 'M12 5.5a6.5 6.5 0 1 0 0 13 6.5 6.5 0 0 0 0-13zM12 11.5v1';
};
