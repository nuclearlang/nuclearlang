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
  test: svg('<path d="M6 2.5h4M6.8 2.5v3.6L3.4 12a1 1 0 0 0 .9 1.5h7.4a1 1 0 0 0 .9-1.5L9.2 6.1V2.5M5.2 10h5.6"/>'),
  lessons: svg('<path d="M2.5 3.5h4a1.5 1.5 0 0 1 1.5 1.5v8a1.5 1.5 0 0 0-1.5-1.5h-4zM13.5 3.5h-4A1.5 1.5 0 0 0 8 5v8a1.5 1.5 0 0 1 1.5-1.5h4z"/>'),
  hint: svg('<path d="M6 11.5h4M6.5 13.5h3M5.2 9.5a4 4 0 1 1 5.6 0c-.5.5-.8 1-.8 2H6c0-1-.3-1.5-.8-2z"/>'),
  ok: svg('<path d="m3.5 8.4 3 3 6-6.6"/>'),
  bad: svg('<path d="m4.5 4.5 7 7M11.5 4.5l-7 7"/>'),
  next: svg('<path d="M3 8h9.5M9 4.5 12.5 8 9 11.5"/>'),
  missing: svg('<path d="M8 1.8 14.5 13.5h-13z"/><path d="M8 6.2v3.4M8 11.6v.2"/>'),
};
