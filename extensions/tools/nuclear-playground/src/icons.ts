// The icons of the Nuclear Playground page: the stroke style of HTTP Connections' (16×16, 1.4 px, round ends,
// `currentColor`). Static markup, never user content.

const svg = (body: string) =>
  `<svg class="ic" viewBox="0 0 16 16" width="16" height="16" aria-hidden="true" focusable="false" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round">${body}</svg>`;

export const ICONS = {
  play: svg('<rect x="1.8" y="2.5" width="12.4" height="11" rx="1.8"/><path d="M4.6 6.2 7 8l-2.4 1.8M8.6 10h2.8"/>'),
  run: svg('<path d="M5 3.2v9.6L12.5 8z" fill="currentColor"/>'),
  stop: svg('<rect x="4" y="4" width="8" height="8" rx="1" fill="currentColor"/>'),
  clear: svg('<path d="M3 4.5h10M6.5 4.5V3h3v1.5M4.4 4.5l.7 8.6c0 .5.4.9.9.9h4c.5 0 .9-.4.9-.9l.7-8.6"/>'),
  console: svg('<path d="M2.5 4.5 6 8l-3.5 3.5M8 12h5.5"/>'),
  missing: svg('<path d="M8 1.8 14.5 13.5h-13z"/><path d="M8 6.2v3.4M8 11.6v.2"/>'),
};
