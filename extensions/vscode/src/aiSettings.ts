// The settings of the AI services (`nuclear.ai.*`, the section "Nuclear: AI services"): the retry policy, the MCP command, the providers' commands and the integrations. The Builder and
// Nuclear Atlas read it as the machine's defaults, with their own sections (`../../tools/<tool>/src/settings.ts`) and the
// spending's (`spending.ts`); a project's `.nuclear/builder.json` still wins (it is shared with CI). Jira's
// credentials live in the secret storage.
import * as vscode from 'vscode';
import { l10n } from './i18n';
import { JiraAuth, RetryPolicy, toolEnv } from '../../tools/nuclear-builder/src/support';

export const JIRA_SECRET = 'nuclear.builder.jira';

export interface AiSettings {
  /** The MCP server's command, started with no argument by an AI client. */
  mcpCommand: string;
  retry: RetryPolicy;
}

export function aiSettings(): AiSettings {
  const c = vscode.workspace.getConfiguration('nuclear.ai');
  return {
    mcpCommand: c.get('mcpCommand', 'nuclear-mcp'),
    retry: { attempts: c.get('retry.attempts', 5), baseMs: c.get('retry.baseMs', 1000), maxMs: c.get('retry.maxMs', 30000) },
  };
}

/** The environment the Builder's engine starts with. The local models are on standby (ADR-platform-0013): no model
 * is passed. */
export function serviceEnv(): NodeJS.ProcessEnv {
  return toolEnv();
}

/** Jira's site, email and token from the secret storage; asked (and kept) when missing or when `ask`. */
export async function jiraAuth(context: vscode.ExtensionContext, ask: boolean): Promise<JiraAuth | undefined> {
  const saved = await context.secrets.get(JIRA_SECRET);
  if (saved && !ask) return JSON.parse(saved) as JiraAuth;
  // the site and the email are settings (nuclear.ai.jira.*); only the token is a secret
  const c = vscode.workspace.getConfiguration('nuclear.ai');
  const baseUrl = c.get('jira.site', '') || (await vscode.window.showInputBox({ title: 'Jira (1/3)', prompt: l10n.t('Your Jira site'), placeHolder: 'https://your-team.atlassian.net', ignoreFocusOut: true }));
  if (!baseUrl) return undefined;
  const email = c.get('jira.email', '') || (await vscode.window.showInputBox({ title: 'Jira (2/3)', prompt: l10n.t('The email of your Atlassian account'), ignoreFocusOut: true }));
  if (!email) return undefined;
  await c.update('jira.site', baseUrl, vscode.ConfigurationTarget.Global);
  await c.update('jira.email', email, vscode.ConfigurationTarget.Global);
  const token = await vscode.window.showInputBox({ title: 'Jira (3/3)', prompt: l10n.t('An API token (id.atlassian.com → Security → API tokens). Kept in VS Code secret storage.'), password: true, ignoreFocusOut: true });
  if (!token) return undefined;
  const criteriaField = c.get('jira.criteriaField', '');
  const auth: JiraAuth = { baseUrl, email, token, criteriaField: criteriaField || undefined };
  await context.secrets.store(JIRA_SECRET, JSON.stringify(auth));
  return auth;
}
