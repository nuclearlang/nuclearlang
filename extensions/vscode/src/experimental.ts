// Nuclear Builder and the chat are experimental: hidden until the setting `nuclear.experimental` is on (the button
// "Experimental" of Settings and integrations). Nothing of theirs is deleted while it is off: only not shown.

import * as vscode from 'vscode';
import { l10n } from './i18n';

export const EXPERIMENTAL = 'nuclear.experimental';

/** What stays hidden: the strip's tools, the sections of Settings and integrations, the steps of the AI set-up. */
export const HIDDEN = {
  tools: ['builder', 'teams', 'reports', 'atlas'],
  sections: ['builder', 'spending', 'chat'],
  steps: ['providers', 'team', 'spending'],
} as const;

export const experimental = (): boolean => vscode.workspace.getConfiguration().get<boolean>(EXPERIMENTAL, false);

/** `all` without the hidden ones while the setting is off. */
export const shown = <T extends string>(all: readonly T[], hidden: readonly string[]): T[] => all.filter((x) => experimental() || !hidden.includes(x));

/** A command of an experimental feature run while it is off (a key someone bound, another extension): says where it is turned on. */
export function whenExperimental<A extends unknown[]>(run: (...args: A) => unknown): (...args: A) => unknown {
  return (...args) =>
    experimental() ? run(...args) : void vscode.window.showInformationMessage(l10n.t('Nuclear Builder and the chat are experimental: turn on "Experimental" in Settings and integrations.'));
}

/** The open pages of the experimental features, closed when the setting goes off. */
export async function closeExperimental(): Promise<void> {
  const tabs = vscode.window.tabGroups.all
    .flatMap((g) => g.tabs)
    .filter((t) => t.input instanceof vscode.TabInputWebview && /nuclear\.(builder|teams|reports|atlas|chat)$/.test(t.input.viewType));
  if (tabs.length) await vscode.window.tabGroups.close(tabs, true);
}
