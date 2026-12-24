// The Nuclear workspace (ADR-extensions-0002): one activity bar container where everything of Nuclear meets. A strip of tabs
// (projects on top, tools at the bottom; keyboard first: Ctrl+1..9 and Ctrl+Alt+<letter>) beside a pane that
// depends on the tab: the files of a project (its platform's actions sit in the editor title bar), the endpoints tree of the HTTP Connections tool, the
// open devices. Every tab is a workspace of its own: switching swaps the editor area (the editors of one are
// remembered and closed, those of the other reopened); only the devices stay, like emulators beside the code. A
// welcome page at startup lists the projects and the shortcuts. VS Code's own explorer, search and git are not
// touched: a project opened here is a tab, not a window nor a workspace folder (unless the user adds it).

import { execFile } from 'node:child_process';
import * as fs from 'node:fs';
import * as os from 'node:os';
import * as path from 'node:path';
import * as vscode from 'vscode';
import { Launch, logFile, logSize, reason, RUN_STALL_MS, RunFollower, RunStep } from '../../tools/nuclear-device-manager/src/launch-log';
import { isInstalled } from './card';
import { devices, devicesChanged, isDeviceGroup, PRESETS, revealDevice } from '../../tools/nuclear-device-manager/src/mobile-device';
import { AtlasPanel } from '../../tools/nuclear-atlas/src/panel';
import { MonitorPanel } from '../../tools/nuclear-monitor/src/panel';
import { chatCsp, chatGifKey, chatScript, disposeChat, openChatTab, wireChat } from './chatView';
import { followChatNotices, Notice, notices } from './notifications';
import { chatWhere } from './notify';
import { SettingsPanel } from './settingsPanel';
import { SETUP_DECLINED, SETUP_DONE, SetupPanel } from './setupPanel';
import { watchConnections } from './connections';
import { BuilderPanel, builderSidebar, followChat as followBuilderChat, resumeOrphans, sidebarChanged } from '../../tools/nuclear-builder/src/panel';
import { inline, runOutline, specOfPath, specTree } from '../../tools/nuclear-builder/src/workbench';
import { findProjects, HttpModel, NodeAction, Project, readProject } from '../../tools/nuclear-http-connections/src/httpConnections';
import { ComponentPanel } from '../../tools/nuclear-http-connections/src/panel';
import { contextFor, registerTreeCommands } from './treeMenu';
import { activateScripts } from './scripts';
import { lang, langButton, localize, onDidChangeLang, pageI18n, texts, l10n } from './i18n';
import { STRIP } from './workspaceL10n';
import { WELCOME as WELCOME_TEXTS } from './welcomeL10n';
import { activateEnvironments } from '../../tools/nuclear-environments/src/panel';
import { activateDiagrams, DiagramsPanel } from '../../tools/nuclear-diagrams/src/panel';
import { activatePlayground } from '../../tools/nuclear-playground/src/panel';
import { afterReload, alive, ownPage, appFolder, dialectsOf, emptyState, markerOf, parseDialects, savedHere, PLATFORMS, RECENT, Recent, remember, shownProjects, WorkspaceInfo, workspaceCli, editorWorkspaceOf } from './workspaces';
import { nuclearCommand } from './toolchains';
import { advance, markerHasApps, ONBOARDING, Onboarding, resume, Step, WELCOMED, withoutGone } from './onboarding';
import { toolEnv } from '../../tools/nuclear-builder/src/support';
import { assetUrl } from './assetsPage';
import { closeExperimental, experimental, EXPERIMENTAL, HIDDEN, shown, whenExperimental } from './experimental';

interface Tool {
  id: string;
  label: string;
  /** The word under its icon on the strip (four to six letters). */
  short: string;
  key: string;
  about: string;
  /** What the template page lists as planned; empty for a tool that exists. */
  planned: string[];
  /** The command that opens its own page, for a tool whose page lives outside the workspace. */
  command?: string;
}

/** The tools of the strip, in the chosen language (a function: read when drawn): the AI factory first (the Builder, its
 * company, the chat), then the tools of a running project, then the ones not built yet, the settings last. */
export function tools(): Tool[] {
  const all: Tool[] = [
    {
      id: 'builder',
      label: 'Nuclear Builder',
      short: 'BUILD',
      key: 'Ctrl+Alt+P',
      about: l10n.t('Spec-driven work as a pipeline (ADR-platform-0003): a spec written here or imported from Jira or GitHub goes through plan, code, tests, security, artifacts and deploy, each station worked by the agent or provider of its member; every step shows who did what.'),
      planned: [],
    },
    {
      id: 'teams',
      label: l10n.t('Your software company'),
      short: l10n.t('TEAMS'),
      key: 'Ctrl+Alt+E',
      about: l10n.t('The teams of the software factory: each one a crew of employees by role (analyst, architect, developer, QA, DevOps), who works each one (an agent or a model of a provider) and its budget; a new team in five steps.'),
      planned: [],
      command: 'nuclear.builder.teams',
    },
    {
      id: 'reports',
      label: l10n.t('Reports'),
      short: l10n.t('REPORTS'),
      key: 'Ctrl+Alt+K',
      about: l10n.t("What the factory spent and made: the bill of tokens and money (local against paid, the budget used) and the reports of its work like a sprint's (throughput, cycle time, burndown, cumulative flow, the gates waiting for you, quality, each member's work), from nuclear-builder metrics."),
      planned: [],
      command: 'nuclear.builder.reports',
    },
    {
      id: 'atlas',
      label: 'Nuclear Atlas',
      short: 'ATLAS',
      key: 'Ctrl+Alt+A',
      about: l10n.t("The general agent: a chat about the active project, answered by the agent or provider you pick (nuclear.builder.chat) from its map and Nuclear's manual, the one the agents also read through the MCP; orders with /task run by the project's team, templates from the project, sessions kept in .nuclear/chat."),
      planned: [],
    },
    {
      id: 'diagrams',
      label: 'Nuclear Diagrams',
      short: l10n.t('DIAGRAM'),
      key: 'Ctrl+Alt+D',
      about: l10n.t('The code as a diagram that moves with you: the screens of an app and how one opens another; the architecture as C4, from the whole down to the code. A click on a file locates it. Read only: the compiler draws it from your code.'),
      planned: [],
      command: 'nuclear.diagrams.open',
    },
    {
      id: 'http-connections',
      label: 'HTTP Connections',
      short: 'HTTP',
      key: 'Ctrl+Alt+H',
      about: l10n.t('Every endpoint of every project as a tree by platform, project and component; a component is a tab, each endpoint a tab inside it; environments (ADR-synapsis-0006).'),
      planned: [],
    },
    {
      id: 'devices',
      label: l10n.t('Devices'),
      short: l10n.t('DEVICE'),
      key: 'Ctrl+Alt+V',
      about: l10n.t('The Synapsis devices: as many as you want at once, like emulators, each with its own size and identity; they stay beside the code in every workspace.'),
      planned: [],
    },
    {
      id: 'monitor',
      label: 'Nuclear Monitor',
      short: 'MONITOR',
      key: 'Ctrl+Alt+F',
      about: l10n.t('What your app is doing while it runs: every request, error and message live, and which parts are slow.'),
      planned: [],
      command: 'nuclear.monitor.open',
    },
    {
      id: 'environments',
      label: l10n.t('Environments'),
      short: 'ENV',
      key: 'Ctrl+Alt+Y',
      about: l10n.t('The variables of a project by environment (development, staging, production…): what the code reads with env(), each value and where it comes from (.env files, the keyring), required ones without a value, the active environment; every change through nuclear env.'),
      planned: [],
      command: 'nuclear.environments.open',
    },
    {
      id: 'playground',
      label: 'Nuclear Playground',
      short: 'PLAY',
      key: 'Ctrl+Alt+I',
      about: l10n.t('A place to try Nuclear: write code, run it in the interpreter (nuc) and see what it prints, with no project and no build; examples to start from, and the interactive console in a terminal.'),
      planned: [],
      command: 'nuclear.playground.open',
    },
    {
      id: 'settings',
      label: l10n.t('Settings and integrations'),
      short: l10n.t('SETUP'),
      key: 'Ctrl+Alt+S',
      about: l10n.t("Every setting of the AI loop in one page: the set-up's state, the MCP server in Claude Code, Codex and Cursor, the connections (Jira, GitHub), retries."),
      planned: [],
    },
  ];
  // Nuclear Builder and the chat are experimental: in the strip only with `nuclear.experimental` on
  return all.filter((t) => experimental() || !(HIDDEN.tools as readonly string[]).includes(t.id));
}

/** The actions of a project, by platform: each platform has its own (mobile runs on a device and hot reloads,
 * a backend serves and exposes an API, a web app serves in the browser). */
interface Action {
  id: string;
  label: string;
  key: string;
  title: string;
}
const ACTION_KEYS: Record<string, string> = { run: 'Ctrl+Alt+R', stop: 'Ctrl+Alt+R', debug: 'Ctrl+Alt+G', reload: 'Ctrl+Alt+L', device: 'Ctrl+Alt+V', build: 'Ctrl+Alt+B', test: 'Ctrl+Alt+T', check: 'Ctrl+Alt+C', api: 'Ctrl+Alt+H' };
const action = (id: string, label: string, title: string): Action => ({ id, label, key: ACTION_KEYS[id], title });
const platformActions = (): Record<string, Action[]> => ({
  mobile: [
    action('run', l10n.t('▷ Run'), l10n.t('nuclear build, then the app on the selected Flutter device (no debugger)')),
    action('debug', l10n.t('◉ Debug'), l10n.t('the app with the debugger: breakpoints and steps in the .nuc')),
    action('reload', l10n.t('↻ Reload'), l10n.t('hot reload of the running app (saving a .nuc does it too)')),
    action('device', l10n.t('▭ Device'), l10n.t('run on a Synapsis device inside the editor (the newest one, or a new one)')),
    action('build', l10n.t('⚒ Build'), l10n.t('nuclear build: transpile and prepare the Flutter app')),
    action('test', l10n.t('✓ Test'), 'nuclear test'),
    action('check', l10n.t('☑ Check'), l10n.t('nuclear check: the .nuc files and the architecture rules')),
  ],
  backend: [
    action('run', l10n.t('▷ Serve'), l10n.t('nuclear run: build, then the server (it restarts on every build: saving a .nuc does it)')),
    action('debug', l10n.t('◉ Debug'), l10n.t("the server under the dialect's debugger (debugpy, node): breakpoints and steps in the .nuc")),
    action('test', l10n.t('✓ Test'), 'nuclear test'),
    action('build', l10n.t('⚒ Build'), l10n.t('nuclear build: transpile into build/ (and compile a TypeScript server)')),
    action('check', l10n.t('☑ Check'), l10n.t('nuclear check: the .nuc files and the architecture rules')),
    action('api', '⇄ API', l10n.t('the routes of this backend in the HTTP Connections tool')),
  ],
  web: [
    action('run', l10n.t('▷ Serve'), l10n.t('nuclear run: build, then the dev server (Vite); saving a .nuc updates the page')),
    action('device', l10n.t('▭ Device'), l10n.t('the app in the web device beside the code: desktop, tablet and phone sizes, console, network')),
    action('debug', l10n.t('◉ Debug'), l10n.t('the web device with the debugger attached: breakpoints and steps in the .nuc')),
    action('reload', l10n.t('↻ Reload'), l10n.t('reload the page of the web device')),
    action('build', l10n.t('⚒ Build'), 'nuclear build'),
    action('test', l10n.t('✓ Test'), l10n.t('nuclear test: the tests of the app (vitest)')),
    action('check', l10n.t('☑ Check'), l10n.t('nuclear check: the .nuc files and the architecture rules')),
  ],
});
// what an action runs in the project's terminal; `install` first when the generated app has no packages yet
const TERMINAL_COMMANDS: Record<string, Record<string, string>> = {
  mobile: { build: 'nuclear build', test: 'nuclear test', check: 'nuclear check' },
  backend: { run: 'nuclear run', test: 'nuclear test', build: 'nuclear build', check: 'nuclear check' },
  web: { run: 'nuclear run', build: 'nuclear build', test: 'nuclear test', check: 'nuclear check' },
};

/** The terminal of a project's ▷ Serve (`<name> · run`). */
const serveTerminal = (name: string) => vscode.window.terminals.find((t) => t.name === `${name} · run` && !t.exitStatus);

/** Whether `nuclear run` is running in the terminal: its shell has a `nuclear` child process (`pgrep`). Where the
 * system has no `pgrep` (Windows), a terminal of ▷ Serve that is open counts as serving. */
async function serving(t: vscode.Terminal | undefined): Promise<boolean> {
  const pid = t && !t.exitStatus ? await t.processId : undefined;
  if (!pid) return false;
  if (process.platform === 'win32') return true;
  return new Promise((done) => execFile('pgrep', ['-P', String(pid), '-f', 'nuclear'], (e) => done(!e)));
}

/** ■ Stop: Ctrl+C to `nuclear run` (it ends its server), and the terminal closed when the server is still up a few
 * seconds later (its processes end with it). */
async function stopServing(t: vscode.Terminal): Promise<void> {
  t.sendText('\x03', false);
  for (let i = 0; i < 10; i++) {
    await new Promise((r) => setTimeout(r, 500));
    if (!(await serving(t))) return;
  }
  t.dispose();
}

// the projects opened by hand: this window's folder's own list (workspace state); the global list of 0.84 to 0.88.3
// (`nuclear.workspace.projects` in the global state) showed every window's projects in each, and is no longer read
const SAVED = 'nuclear.workspace.window.projects';
const ACTIVE = 'nuclear.workspace.active';
const LAST_PROJECT = 'nuclear.workspace.lastProject';
const TABS = 'nuclear.workspace.tabs';
const WELCOME = 'nuclear.workspace.welcome';
const CONTAINER = 'workbench.view.extension.nuclear';
const TOOL_PREFIX = 'tool:';
/** A run/debug/device asked for a project that had to join the workspace folders first (user state: the join
 * restarts the extensions or needs a reload, and an untitled multi-root workspace has no workspace state). */
const PENDING = 'nuclear.workspace.pendingAction';
interface PendingAction {
  root: string;
  id: string;
  at: number;
}
const inFolders = (root: string) => vscode.workspace.getWorkspaceFolder(vscode.Uri.file(root)) !== undefined;

/** The dialect badge on a project tab: an icon of the Chernobyl icon theme (Atom Material). */
const DIALECT_ICONS: Record<string, string> = { flutter: 'flutter', react: 'react', fastapi: 'python', nestjs: 'nest', dart: 'dart', python: 'python', typescript: 'typeScript' };


/** A file of the tree opens in the main editor group: the leftmost one that is not a device's. The main group is never
 * locked: a lock found on it (an earlier build could lock it instead of the device's) is lifted. */
async function openInMain(uri: vscode.Uri): Promise<void> {
  const main = vscode.window.tabGroups.all.find((g) => !isDeviceGroup(g));
  await vscode.window.showTextDocument(uri, { viewColumn: main?.viewColumn ?? vscode.ViewColumn.One, preview: true, preserveFocus: false });
  if (main) await vscode.commands.executeCommand('workbench.action.unlockEditorGroup');
}

export function activateWorkspace(context: vscode.ExtensionContext, http: HttpModel): Workspace {
  const ws = new Workspace(context, http);
  // Nuclear Atlas with no project yet (a new workspace, the welcome): its chat on the workspace's folder
  AtlasPanel.fallback = () => ws.chatFolder();
  // Nuclear Monitor follows the workspace's selected app, switches it, and runs a mobile one on a device
  MonitorPanel.projects = () => ws.projects().map((p) => ({ root: p.root, name: p.name, platform: p.platform }));
  MonitorPanel.selected = () => ws.active()?.root;
  MonitorPanel.select = (root) => void context.workspaceState.update(LAST_PROJECT, root).then(() => ws.refresh());
  MonitorPanel.runMobile = (root) => context.workspaceState.update(LAST_PROJECT, root).then(() => ws.action('run'));
  AtlasPanel.workspace = () => { const w = ws.workspace(); return w && !ws.gone() ? { root: w.root, name: w.name } : undefined; };
  // the backend projects' scripts, like npm's: a task per command and the explorer's Nuclear Scripts view
  activateScripts(context, () => ws.projects(), ws.onDidChange.event);
  // the notifications of the agents: a count on each tool's tab, a badge on the strip's icon, Open goes to it
  notices.open = (n) => ws.openNotice(n);
  context.subscriptions.push(notices.onDidChange.event(() => ws.refresh()));
  // back to the window: a workspace or an app deleted meanwhile (a watcher can miss a folder removed whole) drawn crossed out
  context.subscriptions.push(vscode.window.onDidChangeWindowState((s) => s.focused && ws.refresh()));
  // Nuclear Builder and the chat are experimental (`nuclear.experimental`): nothing of theirs starts while it is off.
  // The chat's buttons (a run's gate, a spec's draft, a team offered to a folder's channel) are answered from the
  // start, not only once the Builder's page was opened; runs a closed or crashed editor left half done are
  // recovered and resumed where they stopped
  const startExperimental = () => {
    if (!experimental()) return;
    followChatNotices();
    followBuilderChat();
    setTimeout(() => experimental() && resumeOrphans(ws.projects().map((p) => p.root)), 3000);
  };
  startExperimental();
  context.subscriptions.push(
    vscode.workspace.onDidChangeConfiguration((e) => {
      if (!e.affectsConfiguration(EXPERIMENTAL)) return;
      startExperimental();
      // turned off: its pages close and the chat's connection ends; the strip and the welcome are drawn again
      if (!experimental()) {
        void closeExperimental();
        disposeChat();
      }
      ws.refresh();
    }),
  );
  // the Builder's specs and runs, in the column while the Builder is the open tool (spec 011 requirement 25)
  context.subscriptions.push(sidebarChanged.event(() => ws.builderChanged()));
  // Nuclear Chat (spec 013): the chat as a full tab on the last project, a GIF service's key, its one connection
  context.subscriptions.push(
    vscode.commands.registerCommand('nuclear.chat.open', whenExperimental(() => {
      const root = context.workspaceState.get<string>(LAST_PROJECT) ?? ws.projects()[0]?.root;
      if (root) openChatTab(context, root);
      else void vscode.window.showWarningMessage(l10n.t('Open a Nuclear project to talk to its team.'));
    })),
    vscode.commands.registerCommand('nuclear.chat.gifKey', whenExperimental(() => chatGifKey())),
    { dispose: disposeChat },
  );
  // every external connection, checked now and regularly: a notification when one stops answering
  watchConnections(context);
  registerTreeCommands(context);
  http.extraRoots = () => ws.projects().map((p) => p.root);
  // the Environments page (spec 021): the workspace's projects, the last one first
  activateEnvironments(context, () => ws.projects(), () => context.workspaceState.get<string>(LAST_PROJECT));
  // Nuclear Diagrams: a project chosen on its page is the column's; the piece chosen is selected in the tree
  activateDiagrams(context, {
    projects: () => ws.projects(),
    last: () => context.workspaceState.get<string>(LAST_PROJECT),
    onProject: (root) => void context.workspaceState.update(LAST_PROJECT, root).then(() => ws.refresh()),
    onSelect: (file) => ws.reveal(vscode.Uri.file(file)),
  });
  // Nuclear Playground: its code runs in the last project's folder (a `use` reads its files from there)
  activatePlayground(context, () => context.workspaceState.get<string>(LAST_PROJECT));
  http.refresh();
  ws.refresh();
  // one command per action, so the editor title bar can show the buttons of the active project's platform
  for (const id of ['run', 'debug', 'reload', 'device', 'build', 'test', 'check', 'api']) {
    context.subscriptions.push(vscode.commands.registerCommand(`nuclear.action.${id}`, () => ws.action(id)));
  }
  context.subscriptions.push(vscode.commands.registerCommand('nuclear.action.serve', () => ws.action('run')));
  context.subscriptions.push(vscode.commands.registerCommand('nuclear.action.stop', () => ws.action('stop')));
  // ▷ Serve becomes ■ Stop while the project's `nuclear run` runs: followed on the terminals' changes and every 2 s
  // while a terminal of ▷ Serve is open
  context.subscriptions.push(
    vscode.window.onDidOpenTerminal(() => void ws.checkServing()),
    vscode.window.onDidCloseTerminal(() => void ws.checkServing()),
  );
  const servingTimer = setInterval(() => vscode.window.terminals.some((t) => t.name.endsWith(' · run')) && void ws.checkServing(), 2000);
  context.subscriptions.push({ dispose: () => clearInterval(servingTimer) });
  const cards = vscode.workspace.createFileSystemWatcher('**/.nuclear/project.json');
  context.subscriptions.push(
    vscode.window.registerWebviewViewProvider('nuclear.workspace', ws, { webviewOptions: { retainContextWhenHidden: true } }),
    cards,
    cards.onDidCreate(() => ws.refresh()),
    cards.onDidDelete(() => ws.refresh()),
    vscode.workspace.onDidChangeWorkspaceFolders(() => {
      void ws.loadWorkspace();
      // the Dart extension decides at activation whether the workspace has Flutter projects: reload, then continue
      const pending = context.globalState.get<PendingAction>(PENDING);
      if (pending && inFolders(pending.root)) void vscode.commands.executeCommand('workbench.action.reloadWindow');
    }),
    http.onDidChange(() => ws.activeKey() === TOOL_PREFIX + 'http-connections' && ws.refresh()),
    devicesChanged.event(() => ws.activeKey() === TOOL_PREFIX + 'devices' && ws.refresh()),
    vscode.commands.registerCommand('nuclear.workspace.show', () => vscode.commands.executeCommand(CONTAINER)),
    vscode.commands.registerCommand('nuclear.workspace.project', (index?: number) => ws.selectProject(index)),
    vscode.commands.registerCommand('nuclear.workspace.openProject', () => ws.openProject()),
    vscode.commands.registerCommand('nuclear.workspace.tool', (id?: string) => ws.openTool(id)),
    // a member's direct message or a team's channel in Nuclear Atlas (the Builder's and the company screen's clicks)
    vscode.commands.registerCommand('nuclear.atlas.open', whenExperimental((root?: string, channel?: string) => ws.openAtlas(root, channel))),
    vscode.commands.registerCommand('nuclear.workspace.action', (id?: string) => ws.action(id)),
    vscode.commands.registerCommand('nuclear.workspace.welcome', () => WelcomePanel.show(context, ws)),
    vscode.commands.registerCommand('nuclear.workspace.addToVsCode', () => ws.addToVsCode()),
    // the Nuclear workspaces (spec 022): `nuclear workspace … --json`
    vscode.commands.registerCommand('nuclear.workspace.create', () => ws.createWorkspace()),
    vscode.commands.registerCommand('nuclear.workspace.open', (root?: string) => ws.openWorkspace(root)),
    vscode.commands.registerCommand('nuclear.workspace.addApp', () => ws.addApp()),
    vscode.commands.registerCommand('nuclear.workspace.removeApp', (root?: string) => ws.removeApp(root)),
    vscode.commands.registerCommand('nuclear.workspace.renameApp', (root?: string) => ws.renameApp(root)),
    vscode.commands.registerCommand('nuclear.workspace.menu', () => ws.workspaceMenu()),
  );
  // the workspace that holds VS Code's folder (only it, as VS Code shows only its folder); then the strip draws its apps
  const loaded = ws.loadWorkspace();
  const pending = context.globalState.get<PendingAction>(PENDING);
  if (pending && Date.now() - pending.at < 300_000 && inFolders(pending.root)) {
    void context.globalState.update(PENDING, undefined);
    void ws.go(pending.root).then(() => ws.action(pending.id));
    return ws;
  }
  // the onboarding (the workspace, its apps, the tour, then the AI services) resumes where it was, whatever closed or
  // reloaded the window; once done, the page at startup only when the user turned it on
  const o = resume({
    saved: context.globalState.get<Onboarding>(ONBOARDING),
    welcomed: !!context.globalState.get(WELCOMED),
    servicesDone: !!context.globalState.get(SETUP_DONE) || !!context.globalState.get(SETUP_DECLINED),
    recent: alive(context.globalState.get<Recent[]>(RECENT)).map((r) => ({ root: r.root, apps: markerHasApps(r.root) })),
    now: Date.now(),
  });
  void context.globalState.update(ONBOARDING, o);
  if (o.step === 'services') void SetupPanel.offer(context);
  else if (o.step !== 'done') void loaded.then(() => ws.resumeWelcome(o));
  else if (vscode.workspace.getConfiguration().get<boolean>(WELCOME, false) && vscode.window.tabGroups.all.every((g) => g.tabs.length === 0)) {
    WelcomePanel.show(context, ws);
  }
  return ws;
}

interface SavedTab {
  path: string;
  column: vscode.ViewColumn;
  active: boolean;
}

class Workspace implements vscode.WebviewViewProvider {
  private view: vscode.WebviewView | undefined;
  /** Nuclear Atlas's channels in the column (the chat's `sidebar` part), and the folder and channel it was mounted on. */
  private sideChat: ReturnType<typeof wireChat> | undefined;
  private sideKey = '';
  private filesWatcher: vscode.Disposable | undefined;
  private filesRoot: string | undefined;
  private readonly icons: Icons;
  readonly onDidChange = new vscode.EventEmitter<void>();
  /** The Nuclear workspace open in this window (`nuclear workspace show --json`), when there is one. */
  private current: WorkspaceInfo | undefined;
  /** `loadWorkspace` answered once: until then the column shows no project (see `shownProjects`). */
  private known = false;
  private markerWatch: vscode.Disposable | undefined;
  private installedDialects: Promise<string[]> | undefined;
  /** The onboarding is not done: it owns the AI services' offer (extension.ts makes none). */
  get onboardingActive(): boolean {
    return this.onboarding().step !== 'done';
  }

  constructor(
    private readonly context: vscode.ExtensionContext,
    private readonly http: HttpModel,
  ) {
    this.icons = new Icons(context);
    context.subscriptions.push(
      vscode.workspace.onDidChangeConfiguration((e) => {
        if (e.affectsConfiguration('workbench.iconTheme') || e.affectsConfiguration('files.exclude')) {
          this.icons.load();
          this.refresh();
        }
      }),
    );
  }

  // ---------- what is open ----------

  /** The apps of the open workspace only; without one, the projects of VS Code's folders, then the ones opened by hand. */
  projects(): Project[] {
    const w = this.current;
    return shownProjects(
      this.known,
      w,
      () =>
        w!.apps
          .filter((a) => a.exists && fs.existsSync(path.join(w!.root, a.folder)))
          .map((a) => {
            const root = path.join(w!.root, a.folder);
            return projectAt(root) ?? { root, name: a.name, platform: a.platform, dialect: a.dialect ?? '', contracts: [] };
          }),
      () => findProjects(),
      () => this.saved().flatMap((root) => projectAt(root) ?? []),
    );
  }

  /** The active tab: a project's root, or `tool:<id>`. */
  activeKey(): string {
    const key = this.context.workspaceState.get<string>(ACTIVE);
    if (key?.startsWith(TOOL_PREFIX)) return tools().some((t) => TOOL_PREFIX + t.id === key) ? key : TOOL_PREFIX + 'http-connections';
    const all = this.projects();
    return all.find((p) => p.root === key)?.root ?? all[0]?.root ?? '';
  }

  /** The active project, or the last one when a tool is active (the one the tools act on). */
  active(): Project | undefined {
    const key = this.activeKey();
    const root = key.startsWith(TOOL_PREFIX) ? this.context.workspaceState.get<string>(LAST_PROJECT) : key;
    const all = this.projects();
    return all.find((p) => p.root === root) ?? all[0];
  }

  /** The projects this window opened by hand (Ctrl+Alt+O), kept with its folder (workspace state), the deleted ones
   * left out: another window's never show here. */
  saved(): string[] {
    // a folder's own list of 0.63 to 0.83 (the same key, in this folder's state) is still this window's
    const old = this.context.workspaceState.get<string[]>('nuclear.workspace.projects') ?? [];
    return savedHere([...(this.context.workspaceState.get<string[]>(SAVED) ?? []), ...old], (d) => fs.existsSync(d));
  }

  // ---------- the Nuclear workspace (spec 022) ----------

  /** The open workspace to work on: none when its folder was deleted from the disk (it is only drawn crossed out, so
   * nothing runs in a folder that is not there, and nothing makes it again). */
  workspace(): WorkspaceInfo | undefined {
    return this.gone() ? undefined : this.current;
  }

  /** The open workspace's folder was deleted from the disk (by hand, another program): shown crossed out, never used. */
  gone(): boolean {
    return !!this.current && !fs.existsSync(markerOf(this.current.root));
  }

  /** The recent workspaces whose marker is still there, the last opened first. */
  recent(): Recent[] {
    return alive(this.context.globalState.get<Recent[]>(RECENT));
  }

  private cli(args: string[], cwd?: string): Promise<WorkspaceInfo | null> {
    return workspaceCli(nuclearCommand(), args, cwd && fs.existsSync(cwd) ? cwd : this.workspace()?.root ?? os.homedir(), toolEnv());
  }

  /** The workspace that holds one of VS Code's folders, as VS Code shows only its folder: never another one (the last
   * opened is offered on the empty panel, with the other recent ones, not opened by itself). */
  async loadWorkspace(): Promise<void> {
    let found: WorkspaceInfo | null = null;
    for (const f of vscode.workspace.workspaceFolders ?? []) {
      if (!fs.existsSync(f.uri.fsPath)) continue;
      found = await this.cli(['find'], f.uri.fsPath).catch(() => null);
      if (found) break;
    }
    await this.setWorkspace(found ?? undefined);
  }

  private async setWorkspace(w: WorkspaceInfo | undefined): Promise<void> {
    const moved = w?.root !== this.current?.root;
    this.current = w;
    this.known = true;
    if (w) await this.context.globalState.update(RECENT, remember(this.context.globalState.get<Recent[]>(RECENT), w, Date.now()));
    if (moved) this.watchMarker();
    this.http.refresh();
    this.refresh();
  }

  /** The marker changed (a command, the MCP server, an agent, by hand): its apps read again, once per burst. */
  private watchMarker(): void {
    this.markerWatch?.dispose();
    this.markerWatch = undefined;
    const root = this.current?.root;
    if (!root) return;
    const w = vscode.workspace.createFileSystemWatcher(new vscode.RelativePattern(vscode.Uri.file(root), '.workspace/workspace.nuc'));
    let timer: NodeJS.Timeout | undefined;
    const again = () => {
      clearTimeout(timer);
      timer = setTimeout(() => void this.reload(), 300);
    };
    // the workspace's folder or an app's deleted (or made again) by hand: drawn crossed out at once
    const folders = vscode.workspace.createFileSystemWatcher(new vscode.RelativePattern(vscode.Uri.file(path.dirname(root)), path.basename(root) + '/*'), true, true, false);
    const itself = vscode.workspace.createFileSystemWatcher(new vscode.RelativePattern(vscode.Uri.file(path.dirname(root)), path.basename(root)), false, true, false);
    let draw: NodeJS.Timeout | undefined;
    const redraw = () => { clearTimeout(draw); draw = setTimeout(() => this.refresh(), 300); };
    this.markerWatch = vscode.Disposable.from(w, w.onDidCreate(again), w.onDidChange(again), w.onDidDelete(again), folders, folders.onDidDelete(redraw), itself, itself.onDidDelete(redraw), itself.onDidCreate(redraw), { dispose: () => { clearTimeout(timer); clearTimeout(draw); } });
    this.context.subscriptions.push(this.markerWatch);
  }

  private async reload(): Promise<void> {
    const root = this.current?.root;
    if (root) await this.setWorkspace(afterReload(this.current, await this.cli(['show', '--workspace', root], root).catch(() => null), fs.existsSync(markerOf(root))));
  }

  /** Runs a change of the workspace with a progress notification; a refusal is shown with the command's message. */
  private async change(title: string, args: string[], cwd?: string): Promise<WorkspaceInfo | undefined> {
    try {
      const w = await vscode.window.withProgress({ location: vscode.ProgressLocation.Notification, title }, () => this.cli(args, cwd));
      return w ?? undefined;
    } catch (e) {
      void vscode.window.showErrorMessage(l10n.t('nuclear workspace: {0}', e instanceof Error ? e.message : String(e)));
      return undefined;
    }
  }

  /** *Create a workspace*: its parent folder and its name, `nuclear workspace new`, then it opens. */
  async createWorkspace(parent?: string, name?: string): Promise<WorkspaceInfo | undefined> {
    parent ??= (await vscode.window.showOpenDialog({ canSelectFolders: true, canSelectFiles: false, title: l10n.t('The folder the workspace goes in'), openLabel: l10n.t('Make the workspace here') }))?.[0]?.fsPath;
    if (!parent) return undefined;
    name ??= await vscode.window.showInputBox({ title: l10n.t('The workspace\'s name'), prompt: l10n.t('One business project: its folder is made inside {0}', parent), validateInput: (v) => (/^[^/\\.][^/\\]*$/.test(v.trim()) ? undefined : l10n.t('A plain folder name: no "/", not hidden')) });
    if (!name?.trim()) return undefined;
    const w = await this.change(l10n.t('Creating the workspace {0}…', name.trim()), ['new', path.join(parent, name.trim()), '--name', name.trim()], parent);
    if (w) await this.openIn(w);
    return w;
  }

  /** *Open a workspace…*: a recent one, or a folder (a folder that is not one: offered to make it one). */
  async openWorkspace(root?: string): Promise<void> {
    root ??= (await vscode.window.showOpenDialog({ canSelectFolders: true, canSelectFiles: false, title: l10n.t('Open a Nuclear workspace'), openLabel: l10n.t('Open the workspace') }))?.[0]?.fsPath;
    if (!root) return;
    let w: WorkspaceInfo | null | undefined = await this.cli(['find'], root).catch((e: Error) => (void vscode.window.showErrorMessage(l10n.t('nuclear workspace: {0}', e.message)), undefined));
    if (w === undefined) return;
    if (w === null) {
      const make = l10n.t('Make it a workspace');
      const pick = await vscode.window.showInformationMessage(l10n.t('{0} is not a Nuclear workspace (it has no .workspace/workspace.nuc). Make it one?', path.basename(root)), { modal: true }, make);
      if (pick !== make) return;
      w = await this.change(l10n.t('Creating the workspace {0}…', path.basename(root)), ['new', root], root);
      if (!w) return;
    }
    await this.openIn(w);
  }

  /** An empty window takes the workspace as its folder; any other asks: this window (its folder replaced) or a new one.
   * A window whose folder is already inside the workspace just shows it. */
  private async openIn(w: WorkspaceInfo): Promise<void> {
    await this.context.globalState.update(RECENT, remember(this.context.globalState.get<Recent[]>(RECENT), w, Date.now()));
    // the onboarding goes on with this workspace's apps, here or in the window that opens it (saved first: opening a
    // folder restarts the extensions)
    const onboarding = ['workspace', 'apps'].includes(this.onboarding().step);
    // a folder deleted from the disk keeps nothing: the workspace takes this window without asking
    const folders = (vscode.workspace.workspaceFolders ?? []).map((f) => f.uri.fsPath).filter((f) => fs.existsSync(f));
    const inside = folders.some((f) => f === w.root || f.startsWith(w.root + path.sep));
    if (inside) {
      if (onboarding) await this.setOnboarding('apps', { root: w.root, chosenWindow: 'this' });
      return this.setWorkspace(w);
    }
    let newWindow = false;
    if (folders.length) {
      const here = l10n.t('This window'), apart = l10n.t('A new window');
      const pick = await vscode.window.showInformationMessage(l10n.t('Open the workspace {0}', w.name), { modal: true, detail: l10n.t('This window closes the folder open now ({0}); a new window keeps it.', folders.map((f) => path.basename(f)).join(', ')) }, here, apart);
      if (!pick) return;
      newWindow = pick === apart;
    }
    if (onboarding) await this.setOnboarding('apps', { root: w.root, chosenWindow: newWindow ? 'new' : 'this' });
    // its VS Code workspace when it has one: the Flutter extension sees the mobile apps only as folders of the window
    await vscode.commands.executeCommand('vscode.openFolder', vscode.Uri.file(editorWorkspaceOf(w.root) ?? w.root), { forceNewWindow: newWindow });
    // the new window resumes the welcome (the progress is global): this one hands it over
    if (newWindow && onboarding) WelcomePanel.handOver();
  }

  // ---------- the onboarding (src/onboarding.ts) ----------

  onboarding(): Onboarding {
    const o = this.context.globalState.get<Onboarding>(ONBOARDING) ?? { step: 'done', at: 0 };
    return withoutGone(o);
  }

  /** The onboarding moves on (never back), saved before anything that may reload or close the window. */
  async setOnboarding(to: Step, extra: Partial<Onboarding> = {}): Promise<void> {
    await this.context.globalState.update(ONBOARDING, advance(this.onboarding(), to, Date.now(), extra));
    this.onDidChange.fire();
  }

  /** On activation: the welcome at its step, on the onboarding's workspace (offered when this window shows another). */
  async resumeWelcome(o: Onboarding): Promise<void> {
    if (o.root && this.workspace()?.root !== o.root && fs.existsSync(markerOf(o.root))) {
      const open = l10n.t('Open it'), later = l10n.t('Not now');
      const pick = await vscode.window.showInformationMessage(l10n.t('Continue setting up NuclearLang with the workspace {0}?', path.basename(o.root)), open, later);
      if (pick === open) return this.openWorkspace(o.root);
      if (pick !== later) return;
    }
    WelcomePanel.show(this.context, this);
  }

  /** A workspace to work on: the open one, else the user is offered to create or open one. */
  private async needWorkspace(): Promise<WorkspaceInfo | undefined> {
    const live = this.workspace();
    if (live) return live;
    const create = l10n.t('Create a workspace'), open = l10n.t('Open a workspace…');
    const pick = await vscode.window.showInformationMessage(l10n.t('No Nuclear workspace is open: an app belongs to one.'), create, open);
    if (pick === create) return this.createWorkspace();
    if (pick === open) await this.openWorkspace();
    return undefined;
  }

  /** The dialects of a platform this machine has, its default first. */
  async dialects(platform: string): Promise<string[]> {
    this.installedDialects ??= new Promise((resolve) =>
      execFile(nuclearCommand(), ['dialect', 'list'], { env: toolEnv(), timeout: 15000, shell: process.platform === 'win32' }, (_e: unknown, out: unknown) => resolve(parseDialects(String(out ?? '')))),
    );
    return dialectsOf(platform, await this.installedDialects);
  }

  /** *Add an app*: its name, its platform and dialect; `nuclear workspace add` makes it (`nuclear new`) in the workspace. */
  async addApp(name?: string, platform?: string, dialect?: string): Promise<WorkspaceInfo | undefined> {
    const w = await this.needWorkspace();
    if (!w) return undefined;
    if (!platform) {
      const about: Record<string, string> = { backend: l10n.t('a server: its API, its database, its agents'), web: l10n.t('a web app in the browser'), mobile: l10n.t('a phone app (Android, iOS)') };
      platform = (await vscode.window.showQuickPick(PLATFORMS.map((p) => ({ label: p, description: about[p] })), { title: l10n.t('Add an app to {0}: its platform', w.name) }))?.label;
      if (!platform) return undefined;
    }
    if (!dialect) {
      const all = await this.dialects(platform);
      dialect = all.length > 1 ? (await vscode.window.showQuickPick(all.map((d, i) => ({ label: d, description: i === 0 ? l10n.t('the default') : '' })), { title: l10n.t('The dialect of the {0} app', platform) }))?.label : all[0];
      if (!dialect) return undefined;
    }
    name ??= await vscode.window.showInputBox({ title: l10n.t('The app\'s name'), prompt: l10n.t('Letters, digits and _: its folder in {0}', w.name), validateInput: (v) => (appFolder(v) ? undefined : l10n.t('Letters, digits and _')) });
    if (!name?.trim()) return undefined;
    const done = await this.change(l10n.t('Adding the app {0} (nuclear new)…', name.trim()), ['add', name.trim(), '--platform', platform, '--dialect', dialect, '--workspace', w.root], w.root);
    if (!done) return undefined;
    await this.setWorkspace(done);
    const app = done.apps.find((a) => a.folder === appFolder(name!));
    if (app?.exists) await this.go(path.join(done.root, app.folder));
    return done;
  }

  /** The app of a tab, else one picked. */
  private async pickApp(root: string | undefined, title: string): Promise<{ w: WorkspaceInfo; folder: string; name: string } | undefined> {
    const w = await this.needWorkspace();
    if (!w) return undefined;
    let app = root ? w.apps.find((a) => path.join(w.root, a.folder) === root) : undefined;
    if (!app) {
      if (!w.apps.length) return void vscode.window.showInformationMessage(l10n.t('{0} has no app yet.', w.name)), undefined;
      app = (await vscode.window.showQuickPick(w.apps.map((a) => ({ label: a.name, description: `${a.platform} · ${a.dialect ?? ''}`, detail: a.folder, a })), { title }))?.a;
    }
    return app && { w, folder: app.folder, name: app.name };
  }

  /** *Remove an app*: out of the marker, its folder kept; deleting the folder is a choice of its own, confirmed again. */
  async removeApp(root?: string): Promise<void> {
    const a = await this.pickApp(root, l10n.t('Remove an app from the workspace'));
    if (!a) return;
    const keep = l10n.t('Remove, keep the folder'), del = l10n.t('Remove and delete the folder…');
    const pick = await vscode.window.showWarningMessage(l10n.t('Remove {0} from the workspace {1}?', a.name, a.w.name), { modal: true, detail: l10n.t('The app leaves .workspace/workspace.nuc; its folder {0} stays unless you choose to delete it.', a.folder) }, keep, del);
    if (!pick) return;
    const args = ['remove', a.folder, '--workspace', a.w.root];
    if (pick === del) {
      const sure = l10n.t('Delete the folder');
      const again = await vscode.window.showWarningMessage(l10n.t('Delete the folder {0} and every file in it?', path.join(a.w.root, a.folder)), { modal: true, detail: l10n.t('This cannot be undone.') }, sure);
      if (again !== sure) return;
      args.push('--delete');
    }
    const done = await this.change(l10n.t('Removing the app {0}…', a.name), args, a.w.root);
    if (done) await this.setWorkspace(done);
  }

  /** *Rename an app*: its folder and its entry (the project's own name in its config.nuc stays). */
  async renameApp(root?: string): Promise<void> {
    const a = await this.pickApp(root, l10n.t('Rename an app of the workspace'));
    if (!a) return;
    const to = await vscode.window.showInputBox({ title: l10n.t('Rename {0}', a.folder), value: a.folder, validateInput: (v) => (appFolder(v) ? undefined : l10n.t('Letters, digits and _')) });
    if (!to?.trim() || to.trim() === a.folder) return;
    const done = await this.change(l10n.t('Renaming the app {0}…', a.folder), ['rename', a.folder, to.trim(), '--workspace', a.w.root], a.w.root);
    if (done) await this.setWorkspace(done);
  }

  /** The workspace's menu (its name on the column): rename it, its description, its apps, its marker, another one. */
  async workspaceMenu(): Promise<void> {
    const gone = this.gone();
    // a workspace deleted from the disk offers only another one (its own items would act on a folder that is not there)
    const w = gone ? undefined : this.current;
    type Item = vscode.QuickPickItem & { id: string };
    const items: Item[] = [
      ...(w
        ? [
            { label: `$(edit) ${l10n.t('Rename the workspace')}`, id: 'rename' },
            { label: `$(note) ${l10n.t('Edit its description')}`, description: w.description, id: 'describe' },
            { label: `$(add) ${l10n.t('Add an app')}`, id: 'add' },
            { label: `$(symbol-key) ${l10n.t('Rename an app')}`, id: 'renameApp' },
            { label: `$(trash) ${l10n.t('Remove an app')}`, id: 'removeApp' },
            { label: `$(file-code) ${l10n.t('Open .workspace/workspace.nuc')}`, id: 'marker' },
            ...(experimental() ? [{ label: `$(comment-discussion) ${l10n.t('Do it with me by chat')}`, description: 'Nuclear Atlas', id: 'chat' }] : []),
          ]
        : []),
      ...this.recent()
        .filter((r) => r.root !== w?.root)
        .map((r) => ({ label: `$(history) ${r.name}`, description: r.root, id: 'recent:' + r.root })),
      { label: `$(folder-opened) ${l10n.t('Open a workspace…')}`, id: 'open' },
      { label: `$(new-folder) ${l10n.t('Create a workspace')}`, id: 'create' },
    ];
    const pick = await vscode.window.showQuickPick(items, { title: gone ? l10n.t('{0} was deleted from the disk: open another workspace', this.current!.name) : w ? l10n.t('Workspace {0}', w.name) : l10n.t('Nuclear workspaces') });
    if (!pick) return;
    if (pick.id.startsWith('recent:')) return this.openWorkspace(pick.id.slice(7));
    if (pick.id === 'open') return this.openWorkspace();
    if (pick.id === 'create') return void (await this.createWorkspace());
    if (!w) return;
    if (pick.id === 'add') return void (await this.addApp());
    if (pick.id === 'renameApp') return this.renameApp();
    if (pick.id === 'removeApp') return this.removeApp();
    if (pick.id === 'marker') return void (await vscode.window.showTextDocument(vscode.Uri.file(markerOf(w.root))));
    if (pick.id === 'chat') return this.chat(texts(WELCOME_TEXTS).chatApps.replace('{0}', w.root).replace('{1}', w.name));
    const rename = pick.id === 'rename';
    const v = await vscode.window.showInputBox({ title: rename ? l10n.t('The workspace\'s name') : l10n.t('The workspace\'s description'), value: rename ? w.name : w.description });
    if (v === undefined || (rename && !v.trim())) return;
    const done = await this.change(l10n.t('Changing the workspace {0}…', w.name), ['edit', rename ? '--name' : '--description', v.trim(), '--workspace', w.root], w.root);
    if (done) await this.setWorkspace(done);
  }

  /** *Do it with me by chat*: Nuclear Atlas on the workspace (before there is one, on the editor's own folder for the
   * welcome's chat), `text` in the composer for the user to send; the agent works through the MCP server, which asks
   * the user before each change. */
  chat(text: string): void {
    const where = this.chatFolder();
    void this.go(TOOL_PREFIX + 'atlas').then(() => AtlasPanel.compose(this.context, () => this.projects(), where, text));
  }

  /** The folder a chat opens on without a project: the open workspace, else the editor's own `welcome` folder. */
  chatFolder(): { root: string; name: string } {
    const w = this.current;
    if (w && !this.gone()) return { root: w.root, name: w.name };
    const root = vscode.Uri.joinPath(this.context.globalStorageUri, 'welcome').fsPath;
    fs.mkdirSync(root, { recursive: true });
    return { root, name: l10n.t('Welcome') };
  }

  // ---------- switching ----------

  async go(key: string): Promise<void> {
    const previous = this.activeKey();
    if (previous !== key && !(await this.switchTabs(previous, key))) return;
    // the tool already active (a window reloaded keeps it): its page opens again, it was not reopened by a switch
    if (previous === key) await this.showTool(key);
    await this.context.workspaceState.update(ACTIVE, key);
    if (!key.startsWith(TOOL_PREFIX)) await this.context.workspaceState.update(LAST_PROJECT, key);
    this.refresh();
    await vscode.commands.executeCommand(CONTAINER);
  }

  /** Each tab has its own editors: leaving remembers and closes them, entering reopens its own. The devices stay. */
  private async switchTabs(from: string, to: string): Promise<boolean> {
    const isDevice = (t: vscode.Tab) => t.input instanceof vscode.TabInputWebview && t.input.viewType.endsWith('synapsisDevice');
    // the welcome stays: adding an app from it opens that app, and the user goes on adding the next one there
    const isWelcome = (t: vscode.Tab) => t.input instanceof vscode.TabInputWebview && t.input.viewType.endsWith('nuclear.welcome');
    const open = vscode.window.tabGroups.all.flatMap((g) => g.tabs).filter((t) => !isDevice(t) && !isWelcome(t));
    const saved = this.context.workspaceState.get<Record<string, SavedTab[]>>(TABS, {});
    if (from) {
      saved[from] = open
        .filter((t) => t.input instanceof vscode.TabInputText)
        .map((t) => ({ path: (t.input as vscode.TabInputText).uri.fsPath, column: t.group.viewColumn, active: t.isActive && t.group.isActive }));
      await this.context.workspaceState.update(TABS, saved);
      if (from === TOOL_PREFIX + 'http-connections') this.http.reopen = ComponentPanel.openKeys();
    }
    // the devices belong to the mobile workspaces and the Devices tool: elsewhere they are parked (their apps go on).
    // Parked before the code closes: a device left alone in the editor took its whole width for a moment (and the
    // Devices tool kept it so), and a device panel left over from the previous workspace collapsed into the first
    // column where the reopened code merged into its group; unpark (below) gives it a fresh group beside the code,
    // at the width the user gave it.
    const mobile = to === TOOL_PREFIX + 'devices' || this.projects().find((p) => p.root === to)?.platform === 'mobile';
    await vscode.commands.executeCommand('nuclear.parkDevices');
    // the code's group is never locked (only a device's is): a lock left on it (an earlier build could lock it instead
    // of the device's) kept it standing empty, and the next device took the whole editor
    if (!isDeviceGroup(vscode.window.tabGroups.activeTabGroup)) await vscode.commands.executeCommand('workbench.action.unlockEditorGroup');
    // an unsaved editor is never closed (VS Code would ask to save, as if the window closed): it stays until saved.
    // Only what comes back is closed: the text files (reopened above from `saved`) and this extension's pages; a page
    // of another extension (a chat with its session), a terminal, a diff or a notebook is not ours to close
    const closable = open.filter((t) => !t.isDirty && (t.input instanceof vscode.TabInputText || (t.input instanceof vscode.TabInputWebview && ownPage(t.input.viewType))));
    if (closable.length) await vscode.window.tabGroups.close(closable, true);
    if (await this.showTool(to)) return true;
    for (const t of (saved[to] ?? []).sort((a, b) => Number(a.active) - Number(b.active))) {
      try {
        await vscode.window.showTextDocument(vscode.Uri.file(t.path), { viewColumn: t.column, preview: false, preserveFocus: !t.active });
      } catch {
        // the file is gone
      }
    }
    if (mobile) await vscode.commands.executeCommand('nuclear.unparkDevices'); // beside the code just reopened
    return true;
  }

  /** A tool's page, opened (a tool tab entered, or entered again): true when `to` is a tool. */
  private async showTool(to: string): Promise<boolean> {
    const tool = tools().find((t) => TOOL_PREFIX + t.id === to);
    if (tool) {
      if (tool.id === 'http-connections') ComponentPanel.restore(this.context, this.http, this.http.reopen);
      else if (tool.id === 'devices') {
        // the code is closed here and its emptied group is the only one: VS Code would open a device "beside" it into
        // it, spanning the whole editor; an empty group to its right takes the device instead, so each device keeps
        // the width the user gave it beside the code
        const all = vscode.window.tabGroups.all;
        if (all.length === 1 && !all[0].tabs.length && devices().some((d) => d.status === 'hidden')) {
          await vscode.commands.executeCommand('workbench.action.newGroupRight');
          await vscode.commands.executeCommand('workbench.action.focusLeftGroup');
        }
        await vscode.commands.executeCommand('nuclear.unparkDevices');
      }
      else if (tool.id === 'builder') BuilderPanel.show(this.context, () => this.projects(), this.context.workspaceState.get<string>(LAST_PROJECT));
      else if (tool.id === 'settings') SettingsPanel.show(this.context);
      // in a workspace the chat stays where the user left it (the workspace's own, first): choosing an app to run does not
      // move the conversation; without one it follows the last project, as before
      else if (tool.id === 'atlas') AtlasPanel.setSplit(!!this.view?.visible), AtlasPanel.show(this.context, () => this.projects(), this.workspace() ? undefined : this.context.workspaceState.get<string>(LAST_PROJECT));
      else if (tool.id === 'monitor') await vscode.commands.executeCommand(tool.command!, this.active()?.root);
      else if (tool.id === 'environments' || tool.id === 'diagrams') await vscode.commands.executeCommand(tool.command!, this.context.workspaceState.get<string>(LAST_PROJECT));
      else if (tool.command) await vscode.commands.executeCommand(tool.command);
      else if (tool.planned.length) ToolPanel.show(this.context, tool);
      return true;
    }
    return false;
  }

  async selectProject(index?: number): Promise<void> {
    const all = this.projects();
    let p = index !== undefined ? all[index - 1] : undefined;
    if (index === undefined) {
      const pick = await vscode.window.showQuickPick(
        all.map((x, i) => ({ label: `${i < 9 ? `Ctrl+${i + 1}  ` : ''}${x.name}`, description: `${x.platform ?? ''} · ${x.dialect}`, detail: x.root, x })),
        { placeHolder: l10n.t('Project to show') },
      );
      p = pick?.x;
    }
    if (!p) {
      if (index !== undefined) void vscode.window.showInformationMessage(l10n.t('No project {0} in the Nuclear workspace (Ctrl+Alt+O opens one).', index));
      return;
    }
    await this.go(p.root);
  }

  async openProject(): Promise<void> {
    // a workspace shows its apps only: a project of elsewhere would never appear in it
    if (this.workspace()) {
      const add = l10n.t('Add an app');
      if ((await vscode.window.showInformationMessage(l10n.t('The workspace {0} shows only its apps. Add one to it, or open another workspace.', this.workspace()!.name), add)) === add) await this.addApp();
      return;
    }
    const picked = await vscode.window.showOpenDialog({ canSelectFolders: true, canSelectFiles: false, openLabel: l10n.t('Open as a Nuclear project') });
    const root = picked?.[0]?.fsPath;
    if (!root) return;
    if (!projectAt(root)) {
      void vscode.window.showWarningMessage(l10n.t('{0} is not a Nuclear project (no config.nuc, nuclear.toml or .nuclear/project.json).', path.basename(root)));
      return;
    }
    const saved = this.saved();
    if (!saved.includes(root)) await this.context.workspaceState.update(SAVED, [...saved, root]);
    this.http.refresh();
    await this.go(root);
  }

  /** The right click on an app's tab: rename it, remove it from the workspace. */
  private async appMenu(root: string): Promise<void> {
    const rename = l10n.t('Rename the app…'), remove = l10n.t('Remove it from the workspace…');
    const pick = await vscode.window.showQuickPick([rename, remove], { title: path.basename(root) });
    if (pick === rename) await this.renameApp(root);
    if (pick === remove) await this.removeApp(root);
  }

  async removeProject(root: string): Promise<void> {
    await this.context.workspaceState.update(SAVED, this.saved().filter((r) => r !== root));
    await this.context.workspaceState.update('nuclear.workspace.projects', undefined);
    if (this.activeKey() === root) await this.context.workspaceState.update(ACTIVE, undefined);
    this.http.refresh();
    this.refresh();
  }

  /** *Open* on a notification: its tool, on the run's node or the chat's channel it is about. */
  async openNotice(n: Notice): Promise<void> {
    await this.go(TOOL_PREFIX + n.tool);
    if (n.tool === 'builder') {
      BuilderPanel.show(this.context, () => this.projects(), n.root, n.ref);
      if (n.ref && n.stage) BuilderPanel.drive(this.context, () => this.projects(), { op: 'node', id: n.ref, stage: n.stage, step: n.step });
    } else if (n.tool === 'settings') SettingsPanel.show(this.context);
    else AtlasPanel.show(this.context, () => this.projects(), n.root, chatWhere(n));
  }

  /** Nuclear Atlas on a conversation: `dm-<member>` or a team's channel, of `root` (else the last project). */
  async openAtlas(root?: string, channel?: string): Promise<void> {
    await this.go(TOOL_PREFIX + 'atlas');
    // with no folder asked (the strip's Atlas), the workspace's own chat; a member clicked in the Builder names its project
    AtlasPanel.show(this.context, () => this.projects(), root ?? this.workspace()?.root ?? this.context.workspaceState.get<string>(LAST_PROJECT), channel);
  }

  async openTool(id?: string): Promise<void> {
    let tool = tools().find((t) => t.id === id);
    if (!id) {
      const pick = await vscode.window.showQuickPick(tools().map((t) => ({ label: `${t.key}  ${t.label}`, description: t.about, t })), { placeHolder: l10n.t('Tool to open') });
      tool = pick?.t;
    }
    if (!tool) return;
    await this.go(TOOL_PREFIX + tool.id);
    if (tool.planned.length) ToolPanel.show(this.context, tool);
  }

  // ---------- the actions of a project ----------

  async action(id?: string): Promise<void> {
    const p = this.active();
    if (!p) {
      void vscode.window.showInformationMessage(l10n.t('No project in the Nuclear workspace (Ctrl+Alt+O opens one).'));
      return;
    }
    // ▷ Serve of a backend or web app that already serves: never a second server; its terminal is shown instead.
    // ■ Stop ends it.
    const running = p.platform === 'backend' || p.platform === 'web' ? serveTerminal(p.name) : undefined;
    if (id === 'stop' || (id === 'run' && running)) {
      if (!running || !(await serving(running))) {
        void this.checkServing();
        if (id === 'stop') return;
      } else {
        if (id === 'stop') {
          await stopServing(running);
          return this.checkServing();
        }
        running.show(true);
        const stop = l10n.t('■ Stop');
        if ((await vscode.window.showInformationMessage(l10n.t('{0} is already serving: its terminal is {1}.', p.name, running.name), stop)) === stop) await this.action('stop');
        return;
      }
    }
    const actions = platformActions()[p.platform ?? ''] ?? [];
    let a = actions.find((x) => x.id === id);
    if (!id) {
      const pick = await vscode.window.showQuickPick(actions.map((x) => ({ label: `${x.key}  ${x.label}`, description: x.title, x })), { placeHolder: `${p.name} (${p.platform})` });
      a = pick?.x;
    }
    if (!a) {
      if (id) void vscode.window.showInformationMessage(p.platform ? l10n.t('{0} is a {1} project: it has no "{2}" action.', p.name, p.platform, id) : l10n.t('{0} is a plain project: it has no "{1}" action.', p.name, id));
      return;
    }
    if (p.platform === 'mobile' && ['run', 'debug', 'device'].includes(a.id) && !(await this.inWorkspace(p, a.id))) return;
    if (p.platform === 'mobile' && (a.id === 'run' || a.id === 'debug')) return this.pickDevice(p, a.id);
    if (p.platform === 'web' && a.id === 'device') return vscode.commands.executeCommand('nuclear.webDevice.open', p.root);
    if (p.platform === 'web' && a.id === 'debug') return vscode.commands.executeCommand('nuclear.webDevice.debug', p.root);
    if (p.platform === 'web' && a.id === 'reload') return vscode.commands.executeCommand('nuclear.webDevice.reload', p.root);
    if (a.id === 'debug') return vscode.commands.executeCommand('nuclear.debug', p.root);
    if (a.id === 'reload') return vscode.commands.executeCommand('flutter.hotReload');
    if (a.id === 'device') return this.pickDevice(p, 'device');
    if (a.id === 'api') return this.openTool('http-connections');
    let cmd = TERMINAL_COMMANDS[p.platform ?? '']?.[a.id];
    if (!cmd) return;
    // `nuclear run` installs the packages itself (a step of its log); `test` does not
    if (p.platform !== 'mobile' && a.id === 'test' && !isInstalled(p.root)) cmd = `nuclear install && ${cmd}`;
    const name = `${p.name} · ${a.id}`;
    const terminal = vscode.window.terminals.find((t) => t.name === name) ?? vscode.window.createTerminal({ name, cwd: p.root });
    terminal.show(true);
    const offset = logSize(p.root);
    terminal.sendText(cmd);
    if (a.id === 'run') followRun(p.root, p.name, offset, () => void this.action(a!.id));
    if (a.id === 'run') setTimeout(() => void this.checkServing(), 1500);
  }

  /** The roots whose ▷ Serve runs now (`nuclear run` in their terminal). */
  private served = new Set<string>();

  /** Follows which projects serve: the active one's ▷ Serve becomes ■ Stop (the column's actions, the editor title
   * through the context key `nuclear.serving`). */
  async checkServing(): Promise<void> {
    const now = new Set<string>();
    for (const p of this.projects().filter((x) => x.platform === 'backend' || x.platform === 'web')) {
      if (await serving(serveTerminal(p.name))) now.add(p.root);
    }
    const changed = now.size !== this.served.size || [...now].some((r) => !this.served.has(r));
    this.served = now;
    if (changed) this.refresh();
  }

  /** The Dart extension launches Flutter only for a project inside the workspace folders ("Dart-only workspace"):
   * a project opened as a tab joins them first; the window reloads and `activateWorkspace` continues the action. */
  private async inWorkspace(p: Project, id: string): Promise<boolean> {
    if (inFolders(p.root)) return true;
    await this.context.globalState.update(PENDING, { root: p.root, id, at: Date.now() });
    void vscode.window.showInformationMessage(l10n.t('{0} joins the VS Code workspace folders (the Dart extension runs Flutter only there); the window reloads and the {1} continues.', p.name, id));
    await this.addToVsCode();
    return false;
  }

  /** ▷ Run, ◉ Debug and ▭ Device of a mobile project: the Synapsis devices (shown or hidden) to run on, a new
   * one, any other Flutter device (emulators, phones, Chrome, desktop: Flutter's own picker), or the Devices
   * workspace. */
  private async pickDevice(p: Project, mode: 'run' | 'debug' | 'device'): Promise<void> {
    type Item = vscode.QuickPickItem & { id: string };
    const items: Item[] = [
      ...devices().map((d) => ({ label: `$(device-mobile) ${d.title}`, description: d.status === 'idle' ? l10n.t('free') : d.status === 'hidden' ? l10n.t('running, hidden') : d.status === 'live' ? l10n.t('live · runs again') : l10n.t('starting · runs again'), id: d.id })),
      { label: `$(add) ${l10n.t('New Synapsis device…')}`, description: l10n.t('one more, beside the others'), id: 'new' },
      ...(mode === 'device'
        ? [{ label: `$(layout) ${l10n.t('Devices workspace')}`, description: tools().find((t) => t.id === 'devices')?.key, id: 'tool' }]
        : [{ label: `$(vm) ${l10n.t('Other Flutter device…')}`, description: l10n.t('emulators, phones, Chrome, desktop'), id: 'flutter' }]),
    ];
    const pick = await vscode.window.showQuickPick(items, { placeHolder: mode === 'debug' ? l10n.t('Debug {0} on', p.name) : l10n.t('Run {0} on', p.name) });
    if (!pick) return;
    if (pick.id === 'tool') return this.openTool('devices');
    if (pick.id === 'flutter') {
      await vscode.commands.executeCommand('flutter.selectDevice');
      return vscode.commands.executeCommand(mode === 'debug' ? 'nuclear.debug' : 'nuclear.run', p.root);
    }
    let id: string | undefined = pick.id;
    if (id === 'new') id = (await this.newDevice())?.id;
    if (id) await vscode.commands.executeCommand('nuclear.runOnDevice', id, p.root, mode === 'run');
  }

  /** The mobile project a device runs: the active one, else the only one, else a pick. */
  private async mobileRoot(): Promise<string | undefined> {
    const active = this.active();
    if (active?.platform === 'mobile') return active.root;
    const mobile = this.projects().filter((p) => p.platform === 'mobile');
    if (!mobile.length) {
      void vscode.window.showInformationMessage(l10n.t('No mobile project in the Nuclear workspace: the devices run mobile apps.'));
      return undefined;
    }
    if (mobile.length === 1) return mobile[0].root;
    const pick = await vscode.window.showQuickPick(mobile.map((p) => ({ label: p.name, detail: p.root, root: p.root })), { placeHolder: l10n.t('Mobile project to run on the device') });
    return pick?.root;
  }

  async addToVsCode(): Promise<void> {
    const p = this.active();
    if (!p) return;
    const folders = vscode.workspace.workspaceFolders ?? [];
    if (folders.some((f) => f.uri.fsPath === p.root)) return;
    vscode.workspace.updateWorkspaceFolders(folders.length, 0, { uri: vscode.Uri.file(p.root), name: p.name });
  }

  // ---------- the view ----------

  refresh(): void {
    this.onDidChange.fire();
    const key = this.activeKey();
    const active = key.startsWith(TOOL_PREFIX) ? undefined : this.active();
    // the editor title bar shows the actions of this platform (package.json `editor/title`, `when: nuclear.platform == ...`)
    void vscode.commands.executeCommand('setContext', 'nuclear.platform', active?.platform ?? '');
    const serves = !!active && this.served.has(active.root);
    void vscode.commands.executeCommand('setContext', 'nuclear.serving', serves);
    if (!this.view) return;
    const unread = notices.unread();
    this.view.badge = unread ? { value: unread, tooltip: unread === 1 ? l10n.t('1 notification of the agents') : l10n.t('{0} notifications of the agents', unread) } : undefined;
    const webview = this.view.webview;
    // Nuclear Diagrams has the project's files in the column: a click locates the file in the diagram
    const files = key === TOOL_PREFIX + 'diagrams' ? this.active() : active;
    this.watchFiles(files?.root);
    const tool = tools().find((t) => TOOL_PREFIX + t.id === key);
    const envs = this.http.environments();
    const pane = !tool || tool.id === 'diagrams'
      ? { kind: 'files', project: files && { ctx: JSON.stringify(contextFor(files.platform, files.root, files.root, true)), root: files.root, name: files.name, platform: files.platform, dialect: files.dialect, actions: (tool ? [] : platformActions()[files.platform ?? ''] ?? []).map((x) => (x.id === 'run' && serves ? action('stop', l10n.t('■ Stop'), l10n.t('ends the running server (its terminal: {0} · run)', files.name)) : x)) } }
      : tool.id === 'http-connections'
        ? { kind: 'tree', nodes: this.http.tree(), environment: envs.active }
        : tool.id === 'devices'
          ? { kind: 'devices', devices: devices(), project: this.active()?.name }
          : tool.id === 'builder'
            ? { kind: 'builder', sidebar: builderSidebar() }
            : tool.id === 'atlas' && AtlasPanel.target()
              ? { kind: 'chat' }
              : { kind: 'template', tool: { id: tool.id, label: tool.label, about: tool.about, key: tool.key, soon: tool.planned.length > 0 } };
    const w = this.current;
    const apps = new Set(w?.apps.map((a) => path.join(w.root, a.folder)));
    void webview.postMessage({
      type: 'state',
      // the open Nuclear workspace (its name heads the column), or why there is nothing (the empty panel)
      workspace: w ? { name: w.name, root: w.root, gone: this.gone() } : null,
      // the apps whose folder was deleted from the disk: crossed out on the strip, never opened
      gone: w ? w.apps.filter((a) => this.gone() || !a.exists || !fs.existsSync(path.join(w.root, a.folder))).map((a) => ({ name: a.name, root: path.join(w.root, a.folder), platform: a.platform, dialect: a.dialect ?? '' })) : [],
      empty: !this.known ? null : emptyState(w, this.projects().length, (vscode.workspace.workspaceFolders ?? []).map((f) => f.uri.fsPath), this.recent(), this.gone()),
      projects: this.projects().map((p) => ({
        app: apps.has(p.root),
        root: p.root,
        name: p.name,
        platform: p.platform,
        dialect: p.dialect,
        saved: this.saved().includes(p.root),
        platformIcon: p.platform ? this.icons.uri(webview, 'icons', `platform-${p.platform}.svg`) : undefined,
        dialectIcon: DIALECT_ICONS[p.dialect] ? this.icons.uri(webview, 'icon-themes', 'atom', 'files', `${DIALECT_ICONS[p.dialect]}.svg`) : undefined,
      })),
      active: key,
      tools: tools().map((t) => ({ id: t.id, label: t.label, short: t.short, key: t.key, soon: t.planned.length > 0, unread: t.id === 'atlas' || t.id === 'builder' || t.id === 'settings' ? notices.unread(t.id) : 0 })),
      pane,
      // every tool's notices, newest first: the list at the bottom of the column
      notices: notices.all().map((n) => ({ id: n.id, tool: n.tool, title: n.title, text: n.text, level: n.level, at: n.at, read: n.read })),
    });
    this.syncSide();
  }

  /** Atlas's channels in the column while Atlas is the open tool and the column is seen: mounted on the page's folder
   * and channel, again only when the page moved elsewhere than the column itself opened; the page then shows only
   * the open channel. */
  private syncSide(): void {
    const t = this.view?.visible && this.activeKey() === TOOL_PREFIX + 'atlas' ? AtlasPanel.target() : undefined;
    AtlasPanel.setSplit(!!t);
    if (!t) {
      if (this.sideKey) void this.view?.webview.postMessage({ type: 'chatOff' });
      this.sideKey = '';
      return;
    }
    const key = `${t.root}\n${t.channel}`;
    if (key === this.sideKey) return;
    this.sideKey = key;
    this.sideChat?.receive({ type: 'chatOpen' });
  }

  /** The Builder's specs or runs changed: the column draws them again while the Builder is the open tool. */
  builderChanged(): void {
    if (this.activeKey() === TOOL_PREFIX + 'builder') void this.view?.webview.postMessage({ type: 'builderSidebar', sidebar: builderSidebar() });
  }

  /** New or deleted files of the active project reach the tree. */
  private watchFiles(root: string | undefined): void {
    // the column is drawn again many times a second while a run works: the watcher stays as long as its project does,
    // or a new one would miss what was written while it starts and drop the folders it had not sent yet
    if (root && root === this.filesRoot && this.filesWatcher) return;
    this.filesWatcher?.dispose();
    this.filesWatcher = undefined;
    this.filesRoot = root;
    if (!root) return;
    const w = vscode.workspace.createFileSystemWatcher(new vscode.RelativePattern(root, '**'), false, true, false);
    // a build writes hundreds of files: the folders that changed reach the tree at most every 200 ms
    const dirs = new Set<string>();
    let timer: NodeJS.Timeout | undefined;
    const changed = (uri: vscode.Uri) => {
      dirs.add(path.dirname(uri.fsPath));
      timer ??= setTimeout(() => {
        timer = undefined;
        void this.view?.webview.postMessage({ type: 'refreshDirs', dirs: [...dirs] });
        dirs.clear();
      }, 200);
    };
    this.filesWatcher = vscode.Disposable.from(w, w.onDidCreate(changed), w.onDidDelete(changed), { dispose: () => clearTimeout(timer) });
    // nothing watched the project until now (another tool was open, or another project): its folders are read again
    void this.view?.webview.postMessage({ type: 'refreshDirs', dirs: [], all: true });
  }

  /** The active editor's file is selected in the tree, its folders opened, as the explorer does. */
  reveal(uri: vscode.Uri | undefined): void {
    const root = this.active()?.root;
    if (!root || !uri || uri.scheme !== 'file') return;
    const rel = path.relative(root, uri.fsPath);
    if (!rel || rel.startsWith('..') || path.isAbsolute(rel)) return;
    void this.view?.webview.postMessage({ type: 'reveal', parts: rel.split(path.sep) });
  }

  resolveWebviewView(view: vscode.WebviewView): void {
    this.view = view;
    view.webview.options = { enableScripts: true, localResourceRoots: [vscode.Uri.joinPath(this.context.extensionUri, 'icons'), vscode.Uri.joinPath(this.context.extensionUri, 'icon-themes'), vscode.Uri.joinPath(this.context.extensionUri, 'out')] };
    const localized = localize(view.webview, () => stripHtml(view.webview, this.context.extensionUri), () => ((this.sideKey = ''), this.refresh()));
    // a channel opened in the column opens in Atlas's page
    const side = wireChat(view.webview, 'atlas-side', () => AtlasPanel.target()?.root ?? '', () => AtlasPanel.target()?.channel ?? 'general', {
      part: () => 'sidebar',
      onRead: (channel) => {
        const t = AtlasPanel.target();
        if (!t || this.activeKey() !== TOOL_PREFIX + 'atlas') return;
        this.sideKey = `${t.root}\n${channel}`;
        if (channel !== t.channel) AtlasPanel.show(this.context, () => this.projects(), undefined, channel);
      },
    });
    this.sideChat = side;
    this.sideKey = '';
    const moved = AtlasPanel.moved.event(() => this.syncSide());
    // hidden, the column's page is gone: shown again, the chat is mounted anew
    view.onDidChangeVisibility(() => ((this.sideKey = ''), this.refresh()));
    view.onDidDispose(() => {
      this.view = undefined;
      side.dispose();
      moved.dispose();
      if (this.sideChat === side) this.sideChat = undefined;
      localized.dispose();
      this.watchFiles(undefined);
    });
    this.context.subscriptions.push(vscode.window.onDidChangeActiveTextEditor((e) => this.reveal(e?.document.uri)));
    view.webview.onDidReceiveMessage((m: { type: string; frame?: Record<string, unknown>; op?: string; stage?: string; step?: string; dir?: string; path?: string; root?: string; id?: string; endpoint?: unknown; action?: NodeAction; preset?: string; notice?: number }) => {
      if (side.receive(m)) return;
      switch (m.type) {
        case 'list':
          if (m.dir) {
            const p = this.active();
            const entries = this.icons.entriesOf(view.webview, m.dir).map((e) => ({ ...e, ctx: p && JSON.stringify(contextFor(p.platform, p.root, path.join(m.dir!, e.name), e.dir)) }));
            void view.webview.postMessage({ type: 'entries', dir: m.dir, entries });
          }
          break;
        case 'open':
          if (m.path && !(this.activeKey() === TOOL_PREFIX + 'diagrams' && DiagramsPanel.go(m.path))) void openInMain(vscode.Uri.file(m.path));
          break;
        case 'project':
          if (m.root) void this.go(m.root);
          break;
        case 'remove':
          if (m.root) void this.removeProject(m.root);
          break;
        case 'add':
          // the strip's +: an app of the open workspace, else a project opened by hand
          void (this.workspace() ? this.addApp() : this.gone() ? this.workspaceMenu() : this.openProject());
          break;
        case 'openProject':
          void this.openProject();
          break;
        case 'wsMenu':
          void this.workspaceMenu();
          break;
        case 'wsOpen':
          void this.openWorkspace(m.root);
          break;
        case 'wsCreate':
          void this.createWorkspace();
          break;
        case 'appMenu':
          if (m.root) void this.appMenu(m.root);
          break;
        case 'tool':
          if (m.id) void this.openTool(m.id);
          break;
        case 'builder':
          // a click in the Builder's column drives its page
          if (m.op) BuilderPanel.drive(this.context, () => this.projects(), { op: m.op, id: m.id, stage: m.stage, step: m.step });
          break;
        case 'notice': {
          const n = notices.all().find((x) => x.id === m.notice);
          if (n) void this.openNotice(n);
          break;
        }
        case 'noticeDone':
          if (typeof m.notice === 'number') notices.toggle(m.notice);
          break;
        case 'action':
          void this.action(m.id);
          break;
        case 'endpoint':
          if (m.endpoint) void vscode.commands.executeCommand('nuclear.httpConnections.open', m.endpoint);
          break;
        case 'nodeAction':
          if (m.action?.type === 'updateContracts') void this.http.updateContracts(m.action.root, m.action.name);
          if (m.action?.type === 'addOpenApi') void this.http.addOpenApi();
          if (m.action?.type === 'open' || m.action?.type === 'addSocket' || m.action?.type === 'addMcp') this.http.runAction(m.action);
          break;
        case 'environment':
          void this.http.selectEnvironment();
          break;
        case 'editEnvironments':
          void this.http.editEnvironments();
          break;
        case 'httpRefresh':
          this.http.refresh();
          break;
        case 'newDevice':
          void this.newDevice();
          break;
        case 'device':
          if (m.id) revealDevice(m.id);
          break;
        case 'closeDevice':
          void vscode.commands.executeCommand('nuclear.closeDevice', m.id);
          break;
        case 'runOnDevice':
          void this.mobileRoot().then(async (root) => {
            const p = root ? this.projects().find((x) => x.root === root) : undefined;
            if (p && (await this.inWorkspace(p, 'device'))) await vscode.commands.executeCommand('nuclear.runOnDevice', m.id, root);
          });
          break;
      }
    });
    this.refresh();
  }

  private async newDevice(): Promise<{ id: string } | undefined> {
    const pick = await vscode.window.showQuickPick(
      PRESETS.map((p) => ({ label: p.name, description: `${p.width}×${p.height} · ${p.os}`, name: p.name })),
      { placeHolder: l10n.t('Device to open (one more panel beside the others)') },
    );
    return pick ? vscode.commands.executeCommand<{ id: string }>('nuclear.openDevice', pick.name) : undefined;
  }
}

/** A project by its folder: the card when it exists, else `config.nuc` / `nuclear.toml` read directly. */
function projectAt(root: string): Project | undefined {
  const fromCard = readProject(root);
  if (fromCard) return fromCard;
  const read = (f: string) => {
    try {
      return fs.readFileSync(path.join(root, f), 'utf8');
    } catch {
      return undefined;
    }
  };
  const config = read('config.nuc');
  const toml = read('nuclear.toml');
  if (config === undefined && toml === undefined) return undefined;
  const take = (text: string | undefined, re: RegExp) => (text ? re.exec(text)?.[1] : undefined);
  return {
    root,
    name: take(config, /app\s*\([^)]*name\s*=\s*"([^"]+)"/) ?? take(toml, /^name\s*=\s*"([^"]+)"/m) ?? path.basename(root),
    platform: take(config, /platform\s*=\s*"([^"]+)"/) ?? null,
    dialect: take(config, /dialect\s*=\s*"([^"]+)"/) ?? take(toml, /^dialect\s*=\s*"([^"]+)"/m) ?? '',
    contracts: [],
  };
}

/**
 * The file tree wears the Chernobyl icon theme (the user's one when it is a Chernobyl variant, else the first), with the
 * same lookup VS Code's explorer does: file name, then the longest extension, then the default; folders by name, open or
 * closed. `files.exclude` (plain `**\/name` patterns) hides entries as in the explorer.
 */
class Icons {
  private theme: IconTheme = { iconDefinitions: {}, folderNames: {}, folderNamesExpanded: {}, fileNames: {}, fileExtensions: {}, folder: '', folderExpanded: '', file: '' };
  private excluded = new Set<string>();

  constructor(private readonly context: vscode.ExtensionContext) {
    this.load();
  }

  load(): void {
    const id = vscode.workspace.getConfiguration('workbench').get<string>('iconTheme');
    const slug = id === 'chernobyl-soft-icons' ? 'chernobyl-soft' : 'chernobyl';
    try {
      this.theme = JSON.parse(fs.readFileSync(path.join(this.context.extensionPath, 'icon-themes', `${slug}-icon-theme.json`), 'utf8')) as IconTheme;
    } catch {
      // the icons are generated by theme/icons.mjs; without them the tree has no icons
    }
    this.excluded = new Set(
      Object.entries(vscode.workspace.getConfiguration('files').get<Record<string, boolean>>('exclude', {}))
        .filter(([pattern, on]) => on && /^(\*\*\/)?[^*?{}[\]/]+$/.test(pattern))
        .map(([pattern]) => pattern.replace(/^\*\*\//, '')),
    );
  }

  uri(webview: vscode.Webview, ...parts: string[]): string {
    return assetUrl(webview, this.context.extensionUri, parts.join('/'));
  }

  private icon(webview: vscode.Webview, id: string | undefined): string | undefined {
    const def = id ? this.theme.iconDefinitions[id] : undefined;
    return def ? this.uri(webview, 'icon-themes', ...def.iconPath.replace(/^\.\//, '').split('/')) : undefined;
  }

  entriesOf(webview: vscode.Webview, dir: string): Entry[] {
    const t = this.theme;
    try {
      return fs
        .readdirSync(dir, { withFileTypes: true })
        .filter((e) => e.name !== '.git' && !this.excluded.has(e.name))
        .map((e) => {
          const lower = e.name.toLowerCase();
          if (e.isDirectory()) {
            return { name: e.name, dir: true, icon: this.icon(webview, t.folderNames[lower] ?? t.folder), iconOpen: this.icon(webview, t.folderNamesExpanded[lower] ?? t.folderExpanded) };
          }
          let id = t.fileNames[lower];
          const parts = lower.split('.');
          for (let i = 1; id === undefined && i < parts.length; i++) id = t.fileExtensions[parts.slice(i).join('.')];
          return { name: e.name, dir: false, icon: this.icon(webview, id ?? t.file) };
        })
        .sort((a, b) => Number(b.dir) - Number(a.dir) || a.name.localeCompare(b.name, undefined, { sensitivity: 'base' }));
    } catch {
      return [];
    }
  }
}

interface IconTheme {
  iconDefinitions: Record<string, { iconPath: string }>;
  folderNames: Record<string, string>;
  folderNamesExpanded: Record<string, string>;
  fileNames: Record<string, string>;
  fileExtensions: Record<string, string>;
  folder: string;
  folderExpanded: string;
  file: string;
}

interface Entry {
  name: string;
  dir: boolean;
  icon?: string;
  iconOpen?: string;
}

// ---------------------------------------------------------------- the strip and the pane

/** The glyphs of the endpoints tree and the devices (16 px, stroke = currentColor), like VS Code's codicons. */
const GLYPHS: Record<string, string> = {
  backend: '<rect x="2" y="3" width="12" height="4" rx="1"/><rect x="2" y="9" width="12" height="4" rx="1"/><path d="M4.5 5h.01M4.5 11h.01" stroke-width="2"/>',
  mobile: '<rect x="4.5" y="1.5" width="7" height="13" rx="1.5"/><path d="M7 12.5h2"/>',
  web: '<circle cx="8" cy="8" r="6"/><ellipse cx="8" cy="8" rx="2.5" ry="6"/><path d="M2 8h12"/>',
  project: '<path d="M2 5l6-3 6 3v6l-6 3-6-3zM2 5l6 3 6-3M8 8v6"/>',
  component: '<path d="M6 2C4 2 4 3 4 4v2c0 1-1 2-2 2 1 0 2 1 2 2v2c0 1 0 2 2 2M10 2c2 0 2 1 2 2v2c0 1 1 2 2 2-1 0-2 1-2 2v2c0 1 0 2-2 2"/>',
  get: '<path d="M8 3v10M4 9l4 4 4-4"/>',
  post: '<path d="M8 13V3M4 7l4-4 4 4"/>',
  put: '<path d="M3 13l1-4 7-7 3 3-7 7z"/>',
  patch: '<path d="M3 13l1-4 7-7 3 3-7 7zM9 4l3 3"/>',
  delete: '<path d="M3 4h10M6 4V2h4v2M5 4l1 10h4l1-10"/>',
  law: '<path d="M4 2h6l3 3v9H4zM10 2v3h3M6 8h4M6 11h4"/>',
  check: '<path d="M3 8l3 3 7-7"/>',
  warning: '<path d="M8 2l6 12H2zM8 7v3M8 12v.5"/>',
  book: '<path d="M3 3h4a2 2 0 012 2v9a1 1 0 00-1-1H3zM13 3H9a2 2 0 00-2 2v9a1 1 0 011-1h5z"/>',
  cloud: '<path d="M5 13a3 3 0 010-6 4 4 0 017.7 1A2.5 2.5 0 0112 13z"/>',
  tag: '<path d="M2 2h6l6 6-6 6-6-6zM5 5h.5"/>',
  mcp: '<circle cx="4" cy="8" r="2"/><circle cx="12" cy="3.5" r="2"/><circle cx="12" cy="12.5" r="2"/><path d="M5.8 7l4.4-2.5M5.8 9l4.4 2.5"/>',
  info: '<circle cx="8" cy="8" r="6.5"/><path d="M8 7v4M8 5v.5"/>',
  device: '<rect x="4" y="1.5" width="8" height="13" rx="1.5"/><path d="M7 12.5h2"/>',
};

/** The tools' icons on the strip (24 px grid, a 1.6 line, round joins: the HUD's line), one meaning each. */
const TOOL_ICONS: Record<string, string> = {
  // a factory whose line carries the pieces from station to station
  builder: '<path d="M3 20.5V11l5 3v-3l5 3v-3l5 3V3.5h3v17z"/><path d="M6.5 17.5h1.5M11.25 17.5h1.5M16 17.5h1.5"/>',
  // three people: the company's crews
  teams: '<circle cx="12" cy="8" r="3.2"/><path d="M6.5 19.5a5.5 5.5 0 0 1 11 0"/><circle cx="5.5" cy="10" r="2.2"/><path d="M1.8 18a3.8 3.8 0 0 1 5-3.5"/><circle cx="18.5" cy="10" r="2.2"/><path d="M22.2 18a3.8 3.8 0 0 0-5-3.5"/>',
  // a bar chart with a coin: what the factory made and what it cost
  reports: '<path d="M3 20.5h18M5.5 20.5v-6M10 20.5V9.5M14.5 20.5v-4"/><circle cx="17.5" cy="7" r="3.5"/><path d="M17.5 5.3v3.4"/>',
  // a chat bubble with the agent's spark
  atlas: '<path d="M4.5 4h15A1.5 1.5 0 0 1 21 5.5v10a1.5 1.5 0 0 1-1.5 1.5H10l-4.5 4v-4h-1A1.5 1.5 0 0 1 3 15.5v-10A1.5 1.5 0 0 1 4.5 4z"/><path d="M12 6.8l1.1 2.8 2.8 1.1-2.8 1.1-1.1 2.8-1.1-2.8-2.8-1.1 2.8-1.1z"/>',
  // three boxes and the links between them
  diagrams: '<rect x="3" y="4" width="7" height="6" rx="1.4"/><rect x="14" y="4" width="7" height="6" rx="1.4"/><rect x="8.5" y="15" width="7" height="6" rx="1.4"/><path d="M10 7h4M6.5 10v2.5h11V10M12 12.5V15"/>',
  // a plug, its signal both ways (REST and WebSockets)
  'http-connections': '<path d="M9.5 3v4M14.5 3v4M7 7h10v3.5a5 5 0 0 1-10 0zM12 15.5V21"/><path d="M19.6 4.2a5 5 0 0 1 0 6.6M4.4 4.2a5 5 0 0 0 0 6.6"/>',
  // a phone
  devices: '<rect x="6.5" y="2.5" width="11" height="19" rx="2.2"/><path d="M10.5 18.5h3M11 5.5h2"/>',
  // a gauge with its needle
  monitor: '<path d="M3.5 17.5a8.5 8.5 0 1 1 17 0"/><path d="M12 9.5V11M6.6 11.6l1 1M17.4 11.6l-1 1M12 17.5l3.5-4.5"/><circle cx="12" cy="17.5" r="1.4"/><path d="M3.5 21h17"/>',
  // three layers, one per environment, the top one lit: the active environment
  environments: '<path d="M12 3 3 7.5 12 12l9-4.5z"/><path d="M3 12l9 4.5 9-4.5M3 16.5 12 21l9-4.5"/><circle cx="12" cy="7.5" r="1.2"/>',
  // a terminal's prompt in its window: code typed and run
  playground: '<rect x="3" y="4" width="18" height="16" rx="2.2"/><path d="M7 9.5l3.2 2.5L7 14.5M12.5 15h4.5"/>',
  // a pen's nib
  // a page with its lines
  // a gear
  settings: '<path d="M18.8 9.34L21.32 10.15L21.32 13.85L18.8 14.66L18.69 14.93L19.9 17.28L17.28 19.9L14.93 18.69L14.66 18.8L13.85 21.32L10.15 21.32L9.34 18.8L9.07 18.69L6.72 19.9L4.1 17.28L5.31 14.93L5.2 14.66L2.68 13.85L2.68 10.15L5.2 9.34L5.31 9.07L4.1 6.72L6.72 4.1L9.07 5.31L9.34 5.2L10.15 2.68L13.85 2.68L14.66 5.2L14.93 5.31L17.28 4.1L19.9 6.72L18.69 9.07Z"/><circle cx="12" cy="12" r="3.2"/>',
};

export function stripHtml(webview: vscode.Webview, extension: vscode.Uri): string {
  const nonce = Math.random().toString(36).slice(2);
  const csp = chatCsp(webview);
  return /* html */ `<!DOCTYPE html>
<html lang="${lang()}">
<head>
<meta charset="UTF-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; img-src ${webview.cspSource} ${csp.img}; script-src 'nonce-${nonce}' ${csp.script};">
<style>
  html, body { height: 100%; margin: 0; }
  .strip .nuc-lang { margin: 0 auto 6px; padding: 3px 0; width: 32px; flex-direction: column; gap: 1px; font-size: 9px; border: none; opacity: .7; } .strip .nuc-lang:hover { opacity: 1; }
  body { display: flex; height: 100vh; font-family: var(--vscode-font-family); font-size: 13px; color: var(--vscode-foreground); overflow: hidden; }
  .strip { width: 64px; flex: none; display: flex; flex-direction: column; background: var(--vscode-sideBarSectionHeader-background); border-right: 1px solid var(--vscode-sideBarSectionHeader-border, transparent); overflow: hidden auto; }
  .tools { margin-top: auto; padding-bottom: 6px; flex: none; }
  .tab { position: relative; width: 32px; height: 32px; margin: 5px auto 0; border-radius: 5px; display: grid; place-items: center; font-size: 10px; font-weight: 600; cursor: pointer; opacity: .7; user-select: none; letter-spacing: .02em; }
  .tab:hover { opacity: 1; background: var(--vscode-list-hoverBackground); }
  .section { margin: 14px 8px 4px; font-size: 11px; text-transform: uppercase; letter-spacing: .05em; opacity: .7; }
  .notice { margin: 2px 6px; padding: 5px 8px; border-radius: 4px; cursor: pointer; border-left: 3px solid transparent; display: flex; gap: 8px; align-items: flex-start; }
  .notice .nbody { display: flex; flex-direction: column; gap: 1px; min-width: 0; flex: 1; outline-offset: 2px; }
  .notice .ncheck { flex: none; width: 16px; height: 16px; margin-top: 2px; padding: 0; border-radius: 3px; border: 1px solid var(--vscode-checkbox-border, var(--vscode-foreground)); background: var(--vscode-checkbox-background, transparent); color: var(--vscode-checkbox-foreground, var(--vscode-foreground)); font-size: 11px; line-height: 14px; text-align: center; cursor: pointer; opacity: .75; }
  .notice .ncheck:hover, .notice .ncheck:focus-visible { opacity: 1; }
  .notice.done .ncheck { background: var(--vscode-button-background); border-color: var(--vscode-button-background); color: var(--vscode-button-foreground); opacity: 1; }
  .notice.done .nbody { opacity: .55; } .notice.done b { text-decoration: line-through; font-weight: 600; }
  .notice:hover { background: var(--vscode-list-hoverBackground); } .notice small { opacity: .7; }
  .notice.unread { border-left-color: var(--vscode-activityBarBadge-background); } .notice.error b { color: var(--vscode-errorForeground); }
  .tab .badge { position: absolute; top: -3px; right: -3px; min-width: 14px; height: 14px; padding: 0 3px; box-sizing: border-box; border-radius: 7px; font-size: 9px; line-height: 14px; text-align: center; color: var(--vscode-activityBarBadge-foreground); background: var(--vscode-activityBarBadge-background); opacity: 1; }
  .tab.on { opacity: 1; background: var(--vscode-list-activeSelectionBackground); color: var(--vscode-list-activeSelectionForeground, var(--vscode-foreground)); box-shadow: inset 2px 0 0 var(--vscode-focusBorder); }
  .tab .n { position: absolute; left: 2px; top: 1px; font-size: 8px; opacity: .6; font-weight: 400; }
  .tab img.pi { width: 20px; height: 20px; }
  /* a project's tab: its glyph with the dialect's badge over its name, so each app is told apart at a glance */
  .tab.app { width: 58px; height: auto; min-height: 44px; padding: 5px 2px 4px; box-sizing: border-box; display: flex; flex-direction: column; align-items: center; gap: 3px; }
  .tab.app .ico { position: relative; width: 22px; height: 22px; display: grid; place-items: center; font-size: 10px; }
  .tab.app .nm { max-width: 54px; font-size: 9px; font-weight: 500; line-height: 1.15; text-align: center; letter-spacing: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .tab.app.on .nm { font-weight: 700; }
  .tab img.di { position: absolute; right: -3px; bottom: -3px; width: 14px; height: 14px; border-radius: 3px; background: var(--vscode-sideBar-background); padding: 1px; }
  .tab svg.g { width: 20px; height: 20px; fill: none; stroke: currentColor; stroke-width: 1.4; stroke-linecap: round; stroke-linejoin: round; }
  /* the tools: an icon in its colour over a word, a HUD frame when open */
  .tool { --tc: var(--vscode-foreground); position: relative; width: 38px; height: 40px; margin: 3px auto 0; border-radius: 4px; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 2px; cursor: pointer; user-select: none; color: var(--tc); outline: none; }
  .tool svg { width: 20px; height: 20px; fill: none; stroke: currentColor; stroke-width: 1.6; stroke-linecap: round; stroke-linejoin: round; opacity: .8; transition: opacity .12s, filter .12s; }
  .tool .w { font: 600 7.5px/1 var(--vscode-editor-font-family, monospace); letter-spacing: .06em; color: var(--vscode-foreground); opacity: .55; max-width: 38px; overflow: hidden; text-overflow: clip; white-space: nowrap; }
  .tool:hover { background: color-mix(in srgb, var(--tc) 10%, transparent); } .tool:hover svg { opacity: 1; } .tool:hover .w { opacity: .85; }
  .tool:focus-visible { outline: 1px solid var(--vscode-focusBorder); outline-offset: -1px; }
  .tool.on { background: color-mix(in srgb, var(--tc) 16%, transparent); } .tool.on svg { opacity: 1; filter: drop-shadow(0 0 3px color-mix(in srgb, var(--tc) 70%, transparent)); } .tool.on .w { opacity: 1; color: var(--tc); }
  .tool.on::before, .tool.on::after { content: ''; position: absolute; width: 6px; height: 6px; border: 1.5px solid var(--tc); pointer-events: none; }
  .tool.on::before { left: 0; top: 0; border-right: none; border-bottom: none; } .tool.on::after { right: 0; bottom: 0; border-left: none; border-top: none; }
  .tool .bar { position: absolute; left: -2px; top: 8px; bottom: 8px; width: 2px; border-radius: 1px; background: var(--tc); box-shadow: 0 0 6px var(--tc); opacity: 0; } .tool.on .bar { opacity: 1; }
  .tool.soon svg { opacity: .45; stroke-dasharray: 2.2 1.8; } .tool.soon .w { opacity: .4; }
  .tool .badge { position: absolute; top: 0; right: 0; min-width: 13px; height: 13px; padding: 0 3px; box-sizing: border-box; border-radius: 2px; font: 700 8.5px/11px var(--vscode-editor-font-family, monospace); text-align: center; color: var(--tc); background: var(--vscode-sideBar-background, #000); border: 1px solid var(--tc); box-shadow: 0 0 5px color-mix(in srgb, var(--tc) 75%, transparent); animation: ping 1.6s ease-out 2; }
  @keyframes ping { 0% { box-shadow: 0 0 0 0 color-mix(in srgb, var(--tc) 80%, transparent); } 100% { box-shadow: 0 0 0 6px transparent; } }
  @media (prefers-reduced-motion: reduce) { .tool .badge { animation: none; } }
  .t-builder { --tc: var(--vscode-nuclearHttpConnections-put, var(--vscode-charts-yellow, #cca700)); }
  .t-teams { --tc: var(--vscode-nuclearHttpConnections-component, var(--vscode-charts-purple, #b180d7)); }
  .t-reports { --tc: var(--vscode-nuclearHttpConnections-put, var(--vscode-charts-yellow, #cca700)); }
  .t-atlas { --tc: var(--vscode-nuclearHttpConnections-post, var(--vscode-charts-green, #89d185)); }
  .t-http-connections { --tc: var(--vscode-nuclearHttpConnections-get, var(--vscode-charts-blue, #75beff)); }
  .t-devices { --tc: var(--vscode-nuclearHttpConnections-platform, var(--vscode-charts-green, #89d185)); }
  .t-monitor { --tc: var(--vscode-nuclearHttpConnections-delete, var(--vscode-charts-red, #f14c4c)); }
  .t-diagrams { --tc: var(--vscode-nuclearHttpConnections-patch, var(--vscode-charts-blue, #75beff)); }
  .t-environments { --tc: var(--vscode-nuclearHttpConnections-component, var(--vscode-charts-purple, #b180d7)); }
  .t-playground { --tc: var(--vscode-nuclearHttpConnections-post, var(--vscode-charts-green, #89d185)); }
  .t-settings { --tc: var(--vscode-foreground); }
  .tip { position: fixed; z-index: 3; left: 46px; padding: 6px 9px; border-radius: 4px; font-size: 12px; line-height: 1.35; max-width: 220px; background: var(--vscode-editorHoverWidget-background, var(--vscode-notifications-background)); color: var(--vscode-editorHoverWidget-foreground, var(--vscode-foreground)); border: 1px solid var(--vscode-editorHoverWidget-border, var(--vscode-widget-border, #8886)); border-left: 2px solid var(--tc); box-shadow: 0 2px 8px rgba(0,0,0,.35); pointer-events: none; opacity: 0; transition: opacity .1s; }
  .tip.on { opacity: 1; } .tip b { display: block; } .tip kbd { font-family: var(--vscode-editor-font-family); font-size: 11px; opacity: .8; } .tip small { display: block; opacity: .7; margin-top: 2px; }
  .tab.add { opacity: .5; font-size: 16px; font-weight: 300; border: 1px dashed currentColor; }
  .tab.add:hover { opacity: 1; }
  .tab.ws { margin-top: 6px; border-radius: 50%; font-size: 9px; opacity: .9; border: 1px solid var(--vscode-focusBorder); }
  /* deleted from the disk: faded, a cross over it, its name struck */
  .tab.gone { opacity: .38; cursor: default; } .tab.ws.gone { cursor: pointer; border-style: dashed; }
  .tab.gone::after { content: '✕'; position: absolute; top: -3px; right: -3px; width: 13px; height: 13px; border-radius: 50%; display: grid; place-items: center; font-size: 8px; font-weight: 700; color: var(--vscode-errorForeground); background: var(--vscode-sideBar-background); border: 1px solid var(--vscode-errorForeground); }
  .tab.gone .nm { text-decoration: line-through; }
  .wsbar { display: flex; align-items: center; gap: 6px; padding: 6px 10px 2px; font-size: 11px; cursor: pointer; flex: none; opacity: .85; }
  .wsbar:hover, .wsbar:focus { opacity: 1; outline: none; } .wsbar b { font-weight: 600; text-transform: uppercase; letter-spacing: .04em; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; } .wsbar span { margin-left: auto; opacity: .7; }
  .nows { padding: 12px 10px; line-height: 1.5; } .nows p { margin: 0 0 10px; opacity: .8; }
  .nows button { display: block; width: 100%; margin: 6px 0; padding: 5px 8px; font: inherit; cursor: pointer; color: var(--vscode-button-foreground); background: var(--vscode-button-background); border: none; border-radius: 3px; text-align: left; }
  .nows button.secondary { color: var(--vscode-button-secondaryForeground); background: var(--vscode-button-secondaryBackground); }
  .nows .recent { padding: 4px 6px; border-radius: 3px; cursor: pointer; } .nows .recent:hover, .nows .recent:focus { background: var(--vscode-list-hoverBackground); outline: none; }
  .nows .recent small { display: block; opacity: .6; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .nows a { color: var(--vscode-textLink-foreground); cursor: pointer; }
  .col { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .pane { flex: 1; min-width: 0; min-height: 0; display: flex; flex-direction: column; }
  .chatcol { flex: 1; min-width: 0; min-height: 0; } .chatcol .err { padding: 12px; color: var(--vscode-errorForeground); white-space: pre-wrap; }
  .pane[hidden], .chatcol[hidden] { display: none; }
  .notes { flex: none; max-height: 38%; overflow: auto; border-top: 1px solid var(--vscode-sideBarSectionHeader-border, var(--vscode-widget-border, #8884)); padding-bottom: 4px; } .notes .section { margin-top: 8px; }
  .notice.unread { border-left-color: var(--tc, var(--vscode-activityBarBadge-background)); }
  .head { padding: 6px 10px 4px; font-size: 11px; text-transform: uppercase; letter-spacing: .04em; opacity: .75; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; flex: none; }
  .head b { font-weight: 600; }
  .actions { display: flex; flex-wrap: wrap; gap: 4px; padding: 2px 8px 6px; flex: none; }
  .actions button { font-family: inherit; font-size: 11px; padding: 2px 7px; border-radius: 3px; border: 1px solid var(--vscode-button-border, transparent); background: var(--vscode-button-secondaryBackground); color: var(--vscode-button-secondaryForeground); cursor: pointer; }
  .actions button:hover { background: var(--vscode-button-secondaryHoverBackground); }
  .actions button.primary { background: var(--vscode-button-background); color: var(--vscode-button-foreground); }
  .acc { flex: none; border-top: 1px solid var(--vscode-sideBarSectionHeader-border, var(--vscode-widget-border, #8884)); }
  .acc-h { display: flex; align-items: center; gap: 2px; width: 100%; height: 22px; padding: 0 4px; border: none; background: var(--vscode-sideBarSectionHeader-background, transparent); color: var(--vscode-sideBarSectionHeader-foreground, var(--vscode-foreground)); font: 700 11px var(--vscode-font-family); text-transform: uppercase; cursor: pointer; text-align: left; }
  .acc-h .c { width: 16px; height: 16px; display: flex; transition: transform .1s ease; } .acc-h .c svg { width: 16px; height: 16px; fill: none; stroke: currentColor; stroke-width: 1.3; }
  .acc.open .acc-h .c { transform: rotate(90deg); } .acc-b { display: none; padding-bottom: 4px; } .acc.open .acc-b { display: block; }
  .acc-b .row { padding-left: 20px; gap: 8px; } .acc-b .row .l { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; }
  .acc-b .row .k { flex: none; margin-left: auto; font-family: inherit; font-size: 11px; opacity: .55; } .acc-b .row:hover .k, .acc-b .row:focus .k { opacity: .8; }
  .envbar { display: flex; align-items: center; gap: 6px; padding: 2px 10px 6px; font-size: 11px; opacity: .85; flex: none; }
  .envbar a { color: var(--vscode-textLink-foreground); cursor: pointer; }
  .tree { flex: 1; overflow: auto; }
  .row { display: flex; align-items: center; gap: 3px; height: 22px; line-height: 22px; white-space: nowrap; cursor: pointer; padding-right: 6px; }
  .row:hover { background: var(--vscode-list-hoverBackground); }
  .row.sel { background: var(--vscode-list-activeSelectionBackground); color: var(--vscode-list-activeSelectionForeground, var(--vscode-foreground)); }
  .row .c { width: 14px; flex: none; text-align: center; font-size: 10px; opacity: .7; transition: transform .1s; }
  .row.open .c { transform: rotate(90deg); }
  .row img.i { width: 16px; height: 16px; flex: none; margin-right: 2px; }
  .row svg.g { width: 16px; height: 16px; flex: none; margin-right: 3px; fill: none; stroke: currentColor; stroke-width: 1.3; stroke-linecap: round; stroke-linejoin: round; }
  .row .name { overflow: hidden; text-overflow: ellipsis; }
  .row .desc { opacity: .55; font-size: 11px; margin-left: 4px; overflow: hidden; text-overflow: ellipsis; }
  .row .btn { margin-left: auto; font-size: 11px; padding: 0 6px; border-radius: 3px; opacity: 0; background: var(--vscode-toolbar-hoverBackground); }
  .row:hover .btn { opacity: 1; }
  .row.dir .name { font-weight: 500; }
  .row.nuc .name { color: var(--vscode-nuclearHttpConnections-project); }
  /* the files of a project: VS Code's explorer (twistie, indent guides on hover, selection and focus of a list) */
  .tree.files { outline: none; }
  .tree.files .row { position: relative; gap: 0; padding-right: 8px; }
  .tree.files .row .c { width: 16px; height: 22px; display: flex; align-items: center; justify-content: center; opacity: 1; transition: transform .1s ease; }
  .tree.files .row .c svg { width: 16px; height: 16px; fill: none; stroke: currentColor; stroke-width: 1.3; stroke-linecap: round; stroke-linejoin: round; opacity: .85; }
  .tree.files .row.open .c { transform: rotate(90deg); }
  .tree.files .row img.i { margin: 0 6px 0 0; }
  .tree.files .guide { position: absolute; top: 0; bottom: 0; width: 0; border-left: 1px solid var(--vscode-tree-indentGuidesStroke, #585858); opacity: 0; transition: opacity .1s; pointer-events: none; }
  .tree.files:hover .guide, .tree.files:focus .guide { opacity: .7; }
  .tree.files .row.sel { background: var(--vscode-list-inactiveSelectionBackground); color: var(--vscode-list-inactiveSelectionForeground, var(--vscode-foreground)); }
  .tree.files:focus .row.sel { background: var(--vscode-list-activeSelectionBackground); color: var(--vscode-list-activeSelectionForeground, var(--vscode-foreground)); }
  .tree.files:focus .row.focus { outline: 1px solid var(--vscode-list-focusOutline, var(--vscode-focusBorder)); outline-offset: -1px; }
  .c-platform { color: var(--vscode-nuclearHttpConnections-platform); } .c-project { color: var(--vscode-nuclearHttpConnections-project); } .c-component { color: var(--vscode-nuclearHttpConnections-component); }
  .c-get { color: var(--vscode-nuclearHttpConnections-get); } .c-post { color: var(--vscode-nuclearHttpConnections-post); } .c-put { color: var(--vscode-nuclearHttpConnections-put); } .c-patch { color: var(--vscode-nuclearHttpConnections-patch); } .c-delete { color: var(--vscode-nuclearHttpConnections-delete); }
  .row.ep .name { font-family: var(--vscode-editor-font-family); font-size: 12px; }
  .row.ep .verb { font-weight: 700; font-size: 11px; width: 44px; flex: none; }
  .c-ws, .c-event { color: var(--vscode-nuclearHttpConnections-component); } .row .pbadge { flex: none; margin-left: 6px; padding: 0 4px; border-radius: 3px; font-size: 9px; font-weight: 700; line-height: 14px; letter-spacing: .03em; color: var(--vscode-nuclearHttpConnections-component); border: 1px solid currentColor; opacity: .85; } .row .pbadge.act { cursor: pointer; } .row .pbadge.act:hover { opacity: 1; background: var(--vscode-toolbar-hoverBackground); }
  .dot { width: 8px; height: 8px; border-radius: 50%; flex: none; margin: 0 6px 0 4px; background: var(--vscode-disabledForeground); }
  .dot.live { background: var(--vscode-testing-iconPassed); } .dot.starting { background: var(--vscode-nuclearHttpConnections-put); } .dot.hidden { background: var(--vscode-nuclearHttpConnections-platform); opacity: .6; }
  .empty { padding: 12px 10px; opacity: .7; line-height: 1.5; }
  .empty a { color: var(--vscode-textLink-foreground); cursor: pointer; }
  /* the Builder's column: the specs' tree and the runs' accordion */
  .tree.builder { padding-bottom: 8px; }
  .tree.builder .section { display: flex; align-items: center; gap: 6px; }
  .tree.builder .count { font-size: 10px; padding: 0 5px; border-radius: 8px; background: var(--vscode-badge-background); color: var(--vscode-badge-foreground); letter-spacing: 0; }
  .tree.builder .row { outline: none; } .tree.builder .row:focus { outline: 1px solid var(--vscode-list-focusOutline, var(--vscode-focusBorder)); outline-offset: -1px; }
  .tree.builder .row .desc { margin-left: auto; font-variant-numeric: tabular-nums; }
  .tree.builder .row.grp .name { font-weight: 600; }
  .tree.builder .row.run .name { font-weight: 500; }
  .tree.builder .sub { font-size: 11px; opacity: .6; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; margin: -3px 6px 3px 0; }
  .tree.builder .sub.live { opacity: .85; color: var(--vscode-charts-yellow, #d29922); }
  .bd { width: 7px; height: 7px; border-radius: 50%; flex: none; margin: 0 7px 0 2px; background: var(--vscode-disabledForeground, #8b949e); opacity: .5; }
  .bd.st-passed { background: var(--vscode-testing-iconPassed, #3fb950); opacity: 1; } .bd.st-failed { background: var(--vscode-testing-iconFailed, #f85149); opacity: 1; }
  .bd.st-running, .bd.st-waiting { background: var(--vscode-charts-yellow, #d29922); opacity: 1; animation: bpulse 1.2s infinite; } .bd.st-skipped { background: transparent; border: 1px solid var(--vscode-disabledForeground, #8b949e); box-sizing: border-box; }
  @keyframes bpulse { 50% { opacity: .35; } }
  @media (prefers-reduced-motion: reduce) { .bd { animation: none !important; } }
  .toast { position: fixed; left: 48px; bottom: 10px; max-width: calc(100% - 60px); padding: 6px 10px; border-radius: 4px; font-size: 12px; background: var(--vscode-notifications-background); color: var(--vscode-notifications-foreground); border: 1px solid var(--vscode-notifications-border, var(--vscode-widget-border, transparent)); box-shadow: 0 2px 8px rgba(0,0,0,.3); opacity: 0; transition: opacity .15s; pointer-events: none; z-index: 2; }
  .toast.on { opacity: 1; }
  .toast kbd { font-family: var(--vscode-editor-font-family); font-weight: 600; }
</style>
</head>
<body>
  <div class="strip"><div id="projects"></div><div class="tools" id="tools"></div>${langButton()}</div>
  <div class="col"><div class="chatcol" id="chatcol" hidden></div><div class="pane" id="pane"></div><div class="notes" id="notes" role="log" hidden></div></div>
  <div class="toast" id="toast"></div>
  <div class="tip" id="tip" role="tooltip"></div>
<script nonce="${nonce}">
  ${pageI18n(STRIP)}
  ${inline({ specTree, specOfPath, runOutline })}
  const GLYPHS = ${JSON.stringify(GLYPHS)};
  const TOOL_ICONS = ${JSON.stringify(TOOL_ICONS)};
  const $ = (id) => document.getElementById(id);
  ${chatScript(webview, extension)}
  const side = nuclearChat((m) => vscode.postMessage(m));
  let state = { projects: [], active: '', tools: [], pane: { kind: 'files' } };
  const loaded = {};          // dir -> entries
  const expanded = new Set(); // absolute paths of open folders
  const collapsed = new Set(); // tree node ids the user closed (nodes start open)
  let selected = '';
  let toastTimer;
  const el = (tag, cls, text) => { const d = document.createElement(tag); if (cls) d.className = cls; if (text !== undefined) d.textContent = text; return d; };

  function toast(key, what) {
    const box = $('toast');
    box.innerHTML = '<kbd></kbd> ';
    box.firstChild.textContent = key;
    box.appendChild(document.createTextNode(t('withoutMouse', what)));
    box.classList.add('on');
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => box.classList.remove('on'), 2600);
  }
  function initials(name) {
    const parts = name.replace(/[_-]+/g, ' ').trim().split(/\\s+/);
    return (parts.length > 1 ? parts[0][0] + parts[1][0] : name.slice(0, 2)).toUpperCase();
  }
  function tab(text, title, on) {
    const d = el('div', 'tab' + (on ? ' on' : ''), text);
    d.title = title;
    return d;
  }
  function glyph(name, cls) {
    const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
    s.setAttribute('viewBox', '0 0 16 16'); s.setAttribute('class', 'g ' + (cls || ''));
    s.innerHTML = GLYPHS[name] || GLYPHS.info;
    return s;
  }

  // ---------- the strip ----------
  function renderStrip() {
    const ps = $('projects');
    ps.innerHTML = '';
    // the open workspace heads the strip: its menu (rename, its apps, its marker, another workspace)
    if (state.workspace) {
      const wt = tab(initials(state.workspace.name), t(state.workspace.gone ? 'wsGone' : 'wsTitle', state.workspace.name), false);
      wt.classList.add('ws');
      if (state.workspace.gone) wt.classList.add('gone');
      wt.addEventListener('click', () => vscode.postMessage({ type: 'wsMenu' }));
      ps.appendChild(wt);
    }
    state.projects.forEach((p, i) => {
      const key = i < 9 ? 'Ctrl+' + (i + 1) : '';
      const tb = tab('', p.name + ' · ' + (p.platform || '') + ' ' + p.dialect + (key ? '  (' + key + ')' : '') + (p.app ? '\\n' + t('appHint') : p.saved ? '\\n' + t('removeHint') : ''), p.root === state.active);
      tb.classList.add('app');
      const ico = el('span', 'ico', p.platformIcon ? '' : initials(p.name));
      if (p.platformIcon) { const pi = el('img', 'pi'); pi.src = p.platformIcon; ico.appendChild(pi); }
      if (p.dialectIcon) { const di = el('img', 'di'); di.src = p.dialectIcon; ico.appendChild(di); }
      tb.appendChild(ico);
      tb.appendChild(el('span', 'nm', p.name));
      if (key) tb.appendChild(el('span', 'n', String(i + 1)));
      tb.addEventListener('click', () => { vscode.postMessage({ type: 'project', root: p.root }); if (key) toast(key, t('opens', p.name)); });
      if (p.app) tb.addEventListener('contextmenu', (ev) => { ev.preventDefault(); vscode.postMessage({ type: 'appMenu', root: p.root }); });
      else if (p.saved) tb.addEventListener('contextmenu', (ev) => { ev.preventDefault(); vscode.postMessage({ type: 'remove', root: p.root }); });
      ps.appendChild(tb);
    });
    // an app deleted from the disk: faded and crossed out, its menu only takes it out of the workspace
    (state.gone || []).forEach((g) => {
      const tb = tab('', t('appGone', g.name), false);
      tb.classList.add('app', 'gone');
      tb.appendChild(el('span', 'ico', initials(g.name)));
      tb.appendChild(el('span', 'nm', g.name));
      if (!state.workspace.gone) tb.addEventListener('contextmenu', (ev) => { ev.preventDefault(); vscode.postMessage({ type: 'appMenu', root: g.root }); });
      ps.appendChild(tb);
    });
    const add = tab('+', state.workspace ? t('addApp', state.workspace.name) : t('openTab'), false);
    add.classList.add('add');
    add.addEventListener('click', () => { vscode.postMessage({ type: 'add' }); if (!state.workspace) toast('Ctrl+Alt+O', t('opensAProject')); });
    ps.appendChild(add);
    const ts = $('tools');
    ts.innerHTML = '';
    for (const tool of state.tools) {
      const on = state.active === 'tool:' + tool.id;
      const tb = el('div', 'tool t-' + tool.id + (on ? ' on' : '') + (tool.soon ? ' soon' : ''));
      tb.tabIndex = 0; tb.setAttribute('role', 'button'); tb.setAttribute('aria-pressed', String(on));
      tb.setAttribute('aria-label', tool.label + ' (' + tool.key + ')' + (tool.unread ? ', ' + t('newCount', tool.unread) : ''));
      tb.appendChild(el('span', 'bar'));
      const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
      s.setAttribute('viewBox', '0 0 24 24'); s.setAttribute('aria-hidden', 'true'); s.innerHTML = TOOL_ICONS[tool.id] || '';
      tb.appendChild(s);
      tb.appendChild(el('span', 'w', tool.short));
      if (tool.unread) tb.appendChild(el('span', 'badge', tool.unread > 9 ? '9+' : String(tool.unread)));
      const open = () => { vscode.postMessage({ type: 'tool', id: tool.id }); toast(tool.key, t('opens', tool.label)); };
      tb.addEventListener('click', open);
      tb.addEventListener('keydown', (e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); open(); } });
      const show = () => tip(tb, tool);
      tb.addEventListener('mouseenter', show); tb.addEventListener('focus', show);
      tb.addEventListener('mouseleave', hideTip); tb.addEventListener('blur', hideTip);
      ts.appendChild(tb);
    }
  }
  // the tool's name, its key and its state beside the strip (the strip shows only a word)
  function tip(tb, tool) {
    const box = $('tip');
    box.innerHTML = '';
    box.className = 'tip t-' + tool.id;
    box.appendChild(el('b', '', tool.label));
    box.appendChild(el('kbd', '', tool.key));
    if (tool.soon) box.appendChild(el('small', '', t('notBuilt')));
    if (tool.unread) box.appendChild(el('small', '', t('newCount', tool.unread)));
    const r = tb.getBoundingClientRect();
    box.classList.add('on');
    box.style.top = Math.max(4, Math.min(r.top + r.height / 2 - box.offsetHeight / 2, innerHeight - box.offsetHeight - 4)) + 'px';
  }
  function hideTip() { $('tip').classList.remove('on'); }

  // ---------- the pane ----------
  function renderPane() {
    const pane = $('pane');
    pane.innerHTML = '';
    const p = state.pane;
    // Nuclear Atlas's channels: the chat's own list, mounted by the host (chatPath), kept across redraws
    pane.hidden = p.kind === 'chat';
    $('chatcol').hidden = p.kind !== 'chat';
    if (p.kind === 'files') renderFiles(pane, p);
    else if (p.kind === 'tree') renderHttp(pane, p);
    else if (p.kind === 'devices') renderDevices(pane, p);
    else if (p.kind === 'builder') renderBuilder(pane, p);
    else if (p.kind !== 'chat') renderTemplate(pane, p);
    noticesOf($('notes'), state.notices);
  }
  function head(pane, name, rest) {
    const h = el('div', 'head');
    h.appendChild(el('b', '', name));
    if (rest) h.appendChild(document.createTextNode(' · ' + rest));
    pane.appendChild(h);
  }

  // the files of the active project, and below them its platform's actions as a collapsed accordion like VS Code's
  // npm scripts, apart from the tree (ADR-extensions-0002 rule 6: the actions live in the editor title bar, never
  // inside the file tree; the accordion is for an editor that hides the title bar's, as Cursor does)
  let actionsOpen = false;
  // the open workspace's name over its files: a click opens its menu
  function wsBar(pane) {
    if (!state.workspace) return;
    const b = el('div', 'wsbar'); b.tabIndex = 0; b.setAttribute('role', 'button'); b.title = t('wsTitle', state.workspace.name);
    b.appendChild(el('b', '', state.workspace.name)); b.appendChild(el('span', '', '⋯'));
    b.addEventListener('click', () => vscode.postMessage({ type: 'wsMenu' }));
    b.addEventListener('keydown', (e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); b.click(); } });
    pane.appendChild(b);
  }
  // no workspace and no project: why, the recent workspaces, open one, create one (and the projects opened by hand)
  function renderNoWorkspace(pane, empty) {
    head(pane, t('workspace'));
    const box = el('div', 'nows');
    box.appendChild(el('p', '', empty.reason === 'gone' ? t('wsGoneText', state.workspace?.name ?? '') : t(empty.reason === 'noFolder' ? 'wsNoFolder' : 'wsNotWorkspace')));
    if (empty.recent.length) {
      box.appendChild(el('div', 'section', t('wsRecent')));
      for (const r of empty.recent) {
        const d = el('div', 'recent', r.name); d.tabIndex = 0; d.setAttribute('role', 'button');
        d.appendChild(el('small', '', r.root));
        d.addEventListener('click', () => vscode.postMessage({ type: 'wsOpen', root: r.root }));
        d.addEventListener('keydown', (e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); d.click(); } });
        box.appendChild(d);
      }
    }
    const open = el('button', '', t('wsOpen')); open.addEventListener('click', () => vscode.postMessage({ type: 'wsOpen' }));
    const create = el('button', 'secondary', t('wsCreate')); create.addEventListener('click', () => vscode.postMessage({ type: 'wsCreate' }));
    box.appendChild(open); box.appendChild(create);
    const old = el('p', ''); old.innerHTML = t('wsOrProject'); box.appendChild(old);
    pane.appendChild(box);
    old.querySelector('a')?.addEventListener('click', () => vscode.postMessage({ type: 'openProject' }));
  }
  function renderFiles(pane, p) {
    if (!p.project && state.empty) return renderNoWorkspace(pane, state.empty);
    wsBar(pane);
    if (!p.project) {
      head(pane, state.workspace ? state.workspace.name : t('workspace'));
      const e = el('div', 'empty');
      e.innerHTML = state.workspace ? t('wsNoApp') : t('noProject');
      pane.appendChild(e);
      $('addLink').addEventListener('click', () => vscode.postMessage({ type: 'add' }));
      return;
    }
    head(pane, p.project.name, (p.project.platform || '') + ' ' + p.project.dialect);
    const tree = el('div', 'tree files'); tree.id = 'tree'; tree.tabIndex = 0; tree.dataset.vscodeContext = p.project.ctx;
    tree.addEventListener('keydown', treeKey);
    pane.appendChild(tree);
    renderTree();
    if (p.project.actions.length) {
      const acc = el('div', 'acc' + (actionsOpen ? ' open' : ''));
      const h = el('button', 'acc-h'); h.setAttribute('aria-expanded', String(actionsOpen));
      h.innerHTML = '<span class="c"><svg viewBox="0 0 16 16"><path d="M6 3.5 10.5 8 6 12.5"/></svg></span>';
      h.appendChild(document.createTextNode(t('actions')));
      h.addEventListener('click', () => { actionsOpen = !actionsOpen; acc.classList.toggle('open', actionsOpen); h.setAttribute('aria-expanded', String(actionsOpen)); });
      acc.appendChild(h);
      const list = el('div', 'acc-b');
      for (const a of p.project.actions) {
        const r = el('div', 'row'); r.tabIndex = 0; r.setAttribute('role', 'button');
        r.title = a.title + (a.key ? ' (' + a.key + ')' : '');
        // the action, then its key at the right, dimmed, as a menu of VS Code shows it
        r.appendChild(el('span', 'l', a.label));
        if (a.key) r.appendChild(el('kbd', 'k', a.key));
        r.addEventListener('click', () => vscode.postMessage({ type: 'action', id: a.id }));
        r.addEventListener('keydown', (e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); r.click(); } });
        list.appendChild(r);
      }
      acc.appendChild(list);
      pane.appendChild(acc);
    }
  }
  // shortcut: the explorer's default indent (8 px) and guides on hover, not the user's workbench.tree.* settings
  const INDENT = 8;
  const CHEVRON = '<svg viewBox="0 0 16 16"><path d="M6 3.5 10.5 8 6 12.5"/></svg>';
  let shown = [];   // the rows on screen, in order: what the keyboard walks
  let focused = ''; // the row the keyboard is on
  function need(dir) { if (!(dir in loaded)) { loaded[dir] = null; vscode.postMessage({ type: 'list', dir }); } }
  function rows(dir, depth, out) {
    const entries = loaded[dir];
    if (!entries) { need(dir); return; }
    for (const e of entries) {
      const full = dir.replace(/[\\\\/]$/, '') + '/' + e.name;
      out.push({ full, name: e.name, dir: e.dir, ctx: e.ctx, depth, icon: e.dir && expanded.has(full) ? e.iconOpen : e.icon });
      if (e.dir && expanded.has(full)) rows(full, depth + 1, out);
    }
  }
  function renderTree(scroll) {
    const tree = $('tree');
    if (!tree || state.pane.kind !== 'files' || !state.pane.project) return;
    const list = [];
    rows(state.pane.project.root, 0, list);
    shown = list;
    // the row the keyboard is on, never rewritten while folders load (a reveal waits for them)
    const on = here(focused) ? focused : here(selected) ? selected : (list[0] ? list[0].full : '');
    const frag = document.createDocumentFragment();
    for (const r of list) {
      const d = el('div', 'row' + (r.dir ? ' dir' : '') + (expanded.has(r.full) ? ' open' : '') + (r.full === selected ? ' sel' : '') + (r.full === on ? ' focus' : '') + (r.name.endsWith('.nuc') ? ' nuc' : ''));
      d.style.paddingLeft = (8 + r.depth * INDENT) + 'px';
      for (let k = 0; k < r.depth; k++) { const g = el('span', 'guide'); g.style.left = (16 + k * INDENT) + 'px'; d.appendChild(g); }
      const c = el('span', 'c'); if (r.dir) c.innerHTML = CHEVRON; d.appendChild(c);
      if (r.icon) { const i = el('img', 'i'); i.src = r.icon; d.appendChild(i); }
      d.appendChild(el('span', 'name', r.name));
      d.title = r.full;
      if (r.ctx) d.dataset.vscodeContext = r.ctx;
      d.addEventListener('click', () => { focused = r.full; activate(r); });
      frag.appendChild(d);
    }
    tree.replaceChildren(frag);
    if (scroll) { const f = tree.querySelector('.row.focus'); if (f) f.scrollIntoView({ block: 'nearest' }); }
  }
  /** A click, Enter or Space: a folder opens or closes, a file opens in the editor. */
  function activate(r) {
    selected = r.full;
    if (r.dir) { expanded.has(r.full) ? expanded.delete(r.full) : expanded.add(r.full); }
    else vscode.postMessage({ type: 'open', path: r.full });
    renderTree();
  }
  const here = (full) => shown.some((r) => r.full === full);
  function treeKey(e) {
    const at = here(focused) ? focused : here(selected) ? selected : (shown[0] ? shown[0].full : '');
    const i = shown.findIndex((r) => r.full === at), r = shown[i];
    const go = (j) => { const t = shown[Math.max(0, Math.min(shown.length - 1, j))]; if (t) { focused = t.full; renderTree(true); } };
    switch (e.key) {
      case 'ArrowDown': go(i + 1); break;
      case 'ArrowUp': go(i - 1); break;
      case 'Home': go(0); break;
      case 'End': go(shown.length - 1); break;
      case 'ArrowRight': if (r && r.dir) { if (!expanded.has(r.full)) { expanded.add(r.full); renderTree(true); } else go(i + 1); } break;
      case 'ArrowLeft':
        if (r && r.dir && expanded.has(r.full)) { expanded.delete(r.full); renderTree(true); }
        else if (r) { const up = shown.slice(0, i).reverse().find((x) => x.depth < r.depth); if (up) { focused = up.full; renderTree(true); } }
        break;
      case 'Enter': case ' ': if (r) activate(r); break;
      default: return;
    }
    e.preventDefault();
  }
  /** The active editor's file: its folders open, the file selected, as the explorer does. */
  function reveal(parts) {
    if (!state.pane.project) return;
    let dir = state.pane.project.root.replace(/[\\\\/]$/, '');
    for (const part of parts.slice(0, -1)) { dir += '/' + part; expanded.add(dir); }
    selected = focused = dir + '/' + parts[parts.length - 1];
    renderTree(true);
  }

  // the endpoints tree of the HTTP Connections tool
  function renderHttp(pane, p) {
    head(pane, 'HTTP', t('everyProject'));
    const bar = el('div', 'envbar');
    bar.appendChild(document.createTextNode(t('env') + ' '));
    bar.appendChild(el('b', '', p.environment));
    for (const [label, type, title] of [[t('change'), 'environment', t('changeTitle')], [t('edit'), 'editEnvironments', t('editTitle')], ['↻', 'httpRefresh', t('refresh')]]) {
      bar.appendChild(document.createTextNode(' · '));
      const a = el('a', '', label); a.title = title; a.addEventListener('click', () => vscode.postMessage({ type })); bar.appendChild(a);
    }
    pane.appendChild(bar);
    const tree = el('div', 'tree');
    pane.appendChild(tree);
    if (!p.nodes.length) tree.appendChild(el('div', 'empty', t('noHttp')));
    const walk = (nodes, depth) => {
      for (const n of nodes) {
        const kids = n.children && n.children.length ? n.children : null;
        const open = kids && !collapsed.has(n.id);
        const d = el('div', 'row' + (n.endpoint ? ' ep' : '') + (open ? ' open' : '') + (n.id === selected ? ' sel' : ''));
        d.style.paddingLeft = (6 + depth * 12) + 'px';
        d.appendChild(el('span', 'c', kids ? '▶' : ''));
        if (n.endpoint) {
          d.appendChild(el('span', 'verb c-' + n.icon, n.endpoint.verb.toUpperCase()));
          d.appendChild(el('span', 'name', n.endpoint.path));
        } else {
          d.appendChild(glyph(n.icon, n.color ? 'c-' + n.color : ''));
          d.appendChild(el('span', 'name', n.label));
        }
        if (n.badge) { const b = el('span', 'pbadge' + (n.badge.action ? ' act' : ''), n.badge.label); b.title = n.badge.title; if (n.badge.action) b.addEventListener('click', (ev) => { ev.stopPropagation(); vscode.postMessage({ type: 'nodeAction', action: n.badge.action }); }); d.appendChild(b); }
        if (n.desc) d.appendChild(el('span', 'desc', n.desc));
        if (n.button) { const b = el('span', 'btn', n.button.label); b.title = n.button.title; b.addEventListener('click', (ev) => { ev.stopPropagation(); vscode.postMessage({ type: 'nodeAction', action: n.button.action }); }); d.appendChild(b); }
        d.title = n.tooltip || n.label;
        d.addEventListener('click', () => {
          selected = n.id;
          if (n.endpoint) vscode.postMessage({ type: 'endpoint', endpoint: n.endpoint });
          else if (kids) { collapsed.has(n.id) ? collapsed.delete(n.id) : collapsed.add(n.id); }
          renderPane();
        });
        tree.appendChild(d);
        if (open) walk(kids, depth + 1);
      }
    };
    walk(p.nodes, 0);
  }

  // the devices
  function renderDevices(pane, p) {
    head(pane, t('devices'), p.project ? t('runs', p.project) : '');
    const bar = el('div', 'actions');
    const add = el('button', 'primary', t('newDevice'));
    add.title = t('newDeviceTitle');
    add.addEventListener('click', () => vscode.postMessage({ type: 'newDevice' }));
    bar.appendChild(add);
    pane.appendChild(bar);
    const tree = el('div', 'tree');
    pane.appendChild(tree);
    if (!p.devices.length) tree.appendChild(el('div', 'empty', t('noDevices')));
    for (const d of p.devices) {
      const r = el('div', 'row');
      r.style.paddingLeft = '6px';
      r.appendChild(glyph('device', 'c-platform'));
      r.appendChild(el('span', 'name', d.title));
      r.appendChild(el('span', 'dot ' + d.status));
      r.appendChild(el('span', 'desc', ({ idle: t('stIdle'), starting: t('stStarting'), live: t('stLive'), hidden: t('stHidden') })[d.status] || d.status));
      const run = el('span', 'btn', t('run')); run.title = t('runTitle') + (p.project ? ' (' + p.project + ')' : '');
      run.addEventListener('click', (ev) => { ev.stopPropagation(); vscode.postMessage({ type: 'runOnDevice', id: d.id }); });
      r.appendChild(run);
      const close = el('span', 'btn', '✕'); close.title = t('closeTitle');
      close.addEventListener('click', (ev) => { ev.stopPropagation(); vscode.postMessage({ type: 'closeDevice', id: d.id }); });
      r.appendChild(close);
      r.title = d.status === 'hidden' ? t('showAgain') : t('show');
      r.addEventListener('click', () => vscode.postMessage({ type: 'device', id: d.id }));
      tree.appendChild(r);
    }
  }

  // the Builder's specs by component and layer and its runs as an accordion (its page is the diagram, the chat, the node)
  const bClosed = new Set();  // tree groups the user closed (they start open)
  const bRuns = {};           // run id -> open (a run going on, or the one picked, starts open)
  function renderBuilder(pane, p) {
    const sb = p.sidebar;
    head(pane, 'Nuclear Builder', sb.project);
    const bar = el('div', 'actions');
    const add = el('button', 'primary', t('bNew')); add.title = t('bNewTitle');
    add.addEventListener('click', () => vscode.postMessage({ type: 'builder', op: 'new' }));
    bar.appendChild(add);
    pane.appendChild(bar);
    const tree = el('div', 'tree builder'); tree.id = 'btree';
    pane.appendChild(tree);
    drawBuilder(sb);
  }
  function brow(depth, cls, twisty, parts, title, onClick) {
    const d = el('div', 'row ' + cls);
    d.style.paddingLeft = (6 + depth * 12) + 'px';
    d.tabIndex = 0;
    d.appendChild(el('span', 'c', twisty));
    for (const x of parts) d.appendChild(x);
    if (title) d.title = title;
    d.addEventListener('click', onClick);
    return d;
  }
  const bdot = (s) => el('span', 'bd st-' + (s || 'none'));
  function drawBuilder(sb) {
    const tree = $('btree'); if (!tree) return;
    const top = tree.scrollTop;
    tree.innerHTML = '';
    if (!sb.root) { tree.appendChild(el('div', 'empty', t('bOpening'))); return; }
    const pk = sb.picked || {};
    const section = (text, n) => { const s = el('div', 'section', text); if (n) s.appendChild(el('span', 'count', String(n))); tree.appendChild(s); };
    // the specs
    const groups = W.specTree(sb.specs, sb.runs);
    section(t('bSpecs'));
    if (!groups.length) tree.appendChild(el('div', 'empty', t('bNoSpecs')));
    const group = (key, label, n, depth, kids) => {
      const open = !bClosed.has(key);
      tree.appendChild(brow(depth, 'grp' + (open ? ' open' : ''), '▶', [el('span', 'name', label), el('span', 'desc', String(n))], '', () => { bClosed.has(key) ? bClosed.delete(key) : bClosed.add(key); drawBuilder(sb); }));
      if (open) kids();
    };
    const spec = (x, depth) => tree.appendChild(brow(depth, 'spec' + (pk.spec === x.id ? ' sel' : ''), '', [bdot(x.run), el('span', 'name', x.title)], x.path + '/spec.md', () => vscode.postMessage({ type: 'builder', op: 'spec', id: x.id })));
    for (const g of groups) {
      const label = g.component === '_global' ? t('bWhole') : g.component || t('bUnsorted');
      group('c:' + g.component, label, g.specs.length + g.layers.reduce((n, l) => n + l.specs.length, 0), 0, () => {
        for (const x of g.specs) spec(x, 1);
        for (const l of g.layers) group('c:' + g.component + '/' + l.layer, t('bLayer.' + l.layer), l.specs.length, 1, () => l.specs.forEach((x) => spec(x, 2)));
      });
    }
    // the runs
    const runs = [...sb.runs].sort((a, b) => (sb.running.includes(b.id) ? 1 : 0) - (sb.running.includes(a.id) ? 1 : 0) || b.created - a.created);
    section(t('bRuns'), runs.length);
    if (!runs.length) tree.appendChild(el('div', 'empty', t('bNoRuns')));
    for (const r of runs) {
      const o = W.runOutline(r), live = sb.running.includes(r.id), picked = pk.run === r.id;
      if (!(r.id in bRuns) && (live || picked)) bRuns[r.id] = true;
      const open = !!bRuns[r.id];
      const sub = o.now ? o.now.title : (t('bStatus.' + r.status) || r.status) + ' · ' + new Date(r.created).toLocaleDateString(LANG);
      const name = el('span', 'name', r.spec.title);
      const row = brow(0, 'run' + (open ? ' open' : '') + (picked && !pk.stage ? ' sel' : '') + (live ? ' live' : ''), '▶', [bdot(r.status), name, el('span', 'desc', o.done + '/' + o.total)], sub, () => { bRuns[r.id] = !open || !picked; vscode.postMessage({ type: 'builder', op: 'run', id: r.id }); drawBuilder(sb); });
      tree.appendChild(row);
      tree.appendChild(el('div', 'sub' + (live ? ' live' : ''), sub)).style.paddingLeft = '38px';
      if (!open) continue;
      for (const st of o.stations) {
        const ended = st.steps.filter((x) => x.status === 'passed' || x.status === 'skipped').length;
        const here = picked && pk.stage === st.id;
        tree.appendChild(brow(1, 'stn' + (here && !pk.step ? ' sel' : ''), '', [bdot(st.status), el('span', 'name', st.title), el('span', 'desc', st.steps.length ? ended + '/' + st.steps.length : '')], '', () => vscode.postMessage({ type: 'builder', op: 'node', id: r.id, stage: st.id })));
        if (st.status === 'running' || st.status === 'waiting' || st.status === 'failed' || here)
          for (const x of st.steps) tree.appendChild(brow(2, 'stp' + (here && pk.step === x.id ? ' sel' : ''), '', [bdot(x.status), el('span', 'name', x.title)], x.title, () => vscode.postMessage({ type: 'builder', op: 'node', id: r.id, stage: st.id, step: x.id })));
      }
    }
    tree.scrollTop = top;
  }
  function noticesOf(box, list) {
    box.innerHTML = '';
    box.hidden = !list || !list.length;
    if (box.hidden) return;
    // what the agents did while you were elsewhere, from every tool: newest first, a click goes there
    box.appendChild(el('div', 'section', t('notifications')));
    for (const n of list) {
      const row = el('div', 'notice t-' + n.tool + (n.read ? '' : ' unread') + (n.done ? ' done' : '') + ' ' + n.level);
      // the check before it: whether what it asked is done (a run's wait answered marks it by itself)
      const check = el('button', 'ncheck', n.done ? '✓' : '');
      check.setAttribute('role', 'checkbox'); check.setAttribute('aria-checked', n.done ? 'true' : 'false');
      check.title = n.done ? t('noticeUndo') : t('noticeDone');
      check.addEventListener('click', (e) => { e.stopPropagation(); vscode.postMessage({ type: 'noticeDone', notice: n.id }); });
      check.addEventListener('keydown', (e) => e.stopPropagation());
      const body = el('div', 'nbody');
      body.tabIndex = 0; body.setAttribute('role', 'button');
      body.appendChild(el('b', '', n.title));
      body.appendChild(el('small', '', (n.text ? n.text + ' · ' : '') + new Date(n.at).toLocaleTimeString()));
      const go = () => vscode.postMessage({ type: 'notice', notice: n.id });
      body.addEventListener('click', go);
      body.addEventListener('keydown', (e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); go(); } });
      row.appendChild(check); row.appendChild(body);
      box.appendChild(row);
    }
  }

  function renderTemplate(pane, p) {
    head(pane, p.tool.label, p.tool.soon ? t('template') : '');
    const e = el('div', 'empty');
    e.appendChild(document.createTextNode(p.tool.about + ' '));
    const a = el('a', '', t('openIt')); a.addEventListener('click', () => vscode.postMessage({ type: 'tool', id: p.tool.id }));
    e.appendChild(a); e.appendChild(document.createTextNode(' (' + p.tool.key + ').'));
    pane.appendChild(e);
  }

  window.addEventListener('message', (ev) => {
    const m = ev.data;
    if (m.type === 'state') { state = m; renderStrip(); renderPane(); }
    if (m.type === 'entries') { loaded[m.dir] = m.entries; renderTree(); }
    if (m.type === 'refreshDirs') { let any = false; for (const d of m.all ? Object.keys(loaded) : m.dirs) if (d in loaded) { delete loaded[d]; any = true; } if (any) renderTree(); }
    if (m.type === 'reveal') reveal(m.parts);
    if (m.type === 'builderSidebar' && state.pane.kind === 'builder') { state.pane.sidebar = m.sidebar; drawBuilder(m.sidebar); }
    if (m.type === 'chatFrame') side.frame(m.frame);
    if (m.type === 'chatPath') side.mount($('chatcol'), m.path).catch((x) => chatErr(String(x)));
    if (m.type === 'chatError') chatErr(m.text);
    if (m.type === 'chatOff') { side.unmount(); $('chatcol').replaceChildren(); }
  });
  function chatErr(text) { side.unmount(); const d = el('div', 'err'); d.textContent = text; $('chatcol').replaceChildren(d); }
  document.addEventListener('keydown', (e) => {
    if ((e.key === 'Enter' || e.key === ' ') && e.target.closest?.('#btree .row')) { e.preventDefault(); e.target.click(); }
    if ((e.key === 'ArrowDown' || e.key === 'ArrowUp') && e.target.closest?.('#btree .row')) { e.preventDefault(); const all = [...document.querySelectorAll('#btree .row')], i = all.indexOf(e.target); all[i + (e.key === 'ArrowDown' ? 1 : -1)]?.focus(); }
  });
</script>
</body>
</html>`;
}

// ---------------------------------------------------------------- welcome and tool pages

const shortcuts = (w: Record<keyof typeof WELCOME_TEXTS.en, string>): [string, string][] => [
  ['Ctrl+Alt+N', w.scWorkspace],
  ['Ctrl+1 … Ctrl+9', w.scTabs],
  ['Ctrl+Alt+O', w.scOpen],
  ...tools().map((t): [string, string] => [t.key, t.label]),
  ['Ctrl+Alt+R / G / L', w.scRun],
  ['Ctrl+Alt+B / T / C', w.scBuild],
  ['Ctrl+Alt+W', w.scPage],
];

function page(webview: vscode.Webview, title: string, body: string, nonce: string): string {
  return /* html */ `<!DOCTYPE html>
<html lang="${lang()}">
<head>
<meta charset="UTF-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; img-src ${webview.cspSource}; script-src 'nonce-${nonce}';">
<style>
  body { font-family: var(--vscode-font-family); color: var(--vscode-foreground); max-width: 820px; margin: 0 auto; padding: 32px 24px 48px; line-height: 1.5; }
  h1 { font-weight: 600; font-size: 26px; margin: 0 0 4px; display: flex; align-items: center; gap: 14px; }
  h1 img { width: 44px; height: 44px; }
  h2 { font-size: 12px; text-transform: uppercase; letter-spacing: .06em; opacity: .7; margin: 28px 0 8px; }
  .lead { font-size: 15px; opacity: .9; margin: 0 0 6px; }
  .muted { opacity: .7; font-size: 12px; }
  kbd { font-family: var(--vscode-editor-font-family); font-size: 12px; padding: 1px 6px; border-radius: 3px; background: var(--vscode-keybindingLabel-background); color: var(--vscode-keybindingLabel-foreground); border: 1px solid var(--vscode-keybindingLabel-border); border-bottom-color: var(--vscode-keybindingLabel-bottomBorder); white-space: nowrap; }
  table { border-collapse: collapse; } td { padding: 3px 14px 3px 0; vertical-align: top; }
  .project { display: flex; align-items: center; gap: 12px; padding: 8px 10px; border-radius: 6px; cursor: pointer; border: 1px solid var(--vscode-widget-border, transparent); margin-bottom: 6px; }
  .project:hover { background: var(--vscode-list-hoverBackground); }
  .project.on { box-shadow: inset 3px 0 0 var(--vscode-focusBorder); }
  .project .name { font-weight: 600; } .project .path { opacity: .6; font-size: 12px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .project .grow { flex: 1; min-width: 0; }
  button { font-family: inherit; font-size: 13px; background: var(--vscode-button-background); color: var(--vscode-button-foreground); border: none; border-radius: 3px; padding: 6px 14px; cursor: pointer; }
  button.secondary { background: var(--vscode-button-secondaryBackground); color: var(--vscode-button-secondaryForeground); }
  ul { padding-left: 20px; } li { margin: 2px 0; }
  code { font-family: var(--vscode-editor-font-family); font-size: 12px; }
  .template { border: 1px dashed var(--vscode-widget-border, #888); border-radius: 6px; padding: 14px 18px; margin-top: 18px; }
  label { display: flex; gap: 8px; align-items: center; cursor: pointer; }
  section { border-left: 3px solid var(--vscode-widget-border, #8884); padding: 2px 0 6px 16px; margin: 18px 0; }
  section.now { border-left-color: var(--vscode-focusBorder); } section.done { border-left-color: var(--vscode-testing-iconPassed, #3fb950); }
  section h2 { margin-top: 6px; }
  .form { display: grid; grid-template-columns: repeat(auto-fit, minmax(200px, 1fr)); gap: 10px; margin: 10px 0; }
  .form label { flex-direction: column; align-items: stretch; gap: 4px; font-size: 12px; cursor: default; }
  .form .row { display: flex; gap: 6px; } .form .row input { flex: 1; min-width: 0; }
  input, select { font: inherit; padding: 4px 6px; color: var(--vscode-input-foreground); background: var(--vscode-input-background); border: 1px solid var(--vscode-input-border, var(--vscode-widget-border, transparent)); border-radius: 3px; }
  button.chat { background: transparent; color: var(--vscode-textLink-foreground); border: 1px solid var(--vscode-textLink-foreground); }
  .ok { margin: 8px 0; }
  .cards { display: grid; grid-template-columns: repeat(auto-fill, minmax(220px, 1fr)); gap: 10px; }
  .card { border: 1px solid var(--vscode-widget-border, #8884); border-radius: 6px; padding: 10px 12px; } .card p { margin: 4px 0; font-size: 12px; }
  a { color: var(--vscode-textLink-foreground); cursor: pointer; }
  details { margin: 22px 0 8px; } summary { cursor: pointer; opacity: .8; }
  label.check { display: inline-flex; }
</style>
<title>${title}</title>
</head>
<body>${body}</body>
</html>`;
}

/** The tour of the welcome: one card per tool, what it is and how to open it (`tour.<id>` of welcomeL10n.ts). */
const TOUR = ['workspace', 'diagrams', 'http-connections', 'environments', 'playground', 'builder', 'atlas', 'devices', 'monitor', 'reports', 'settings'] as const;

/**
 * The welcome (spec 022 requirement 5), three short steps: (1) create the workspace, (2) add its apps, (3) a tour of
 * every tool. Each step has *Do it with me by chat*: Nuclear Atlas opens with a first message for the user's agent,
 * which does it through the MCP server, asking before each change. The AI services are the set-up page's
 * (`nuclear.ai.setup`), linked at the end. The page is drawn again only when what it shows changed; what the user typed
 * survives in the webview's state.
 */
class WelcomePanel {
  private static current: WelcomePanel | undefined;
  private readonly panel: vscode.WebviewPanel;
  private readonly listener: vscode.Disposable;
  private readonly nonce = Math.random().toString(36).slice(2);
  private dialects: Record<string, string[]> = {};
  private shown = '';
  /** Closed by the onboarding itself (a new window took it, the AI services' step, a skip): no offer. */
  private handedOver = false;

  /** The welcome closes without offering anything: another window or page goes on with the onboarding. */
  static handOver(): void {
    const c = WelcomePanel.current;
    if (!c) return;
    c.handedOver = true;
    c.panel.dispose();
  }

  private constructor(private readonly context: vscode.ExtensionContext, private readonly ws: Workspace) {
    this.panel = vscode.window.createWebviewPanel('nuclear.welcome', l10n.t('Nuclear workspace'), vscode.ViewColumn.One, {
      enableScripts: true,
      localResourceRoots: [vscode.Uri.joinPath(context.extensionUri, 'icons')],
    });
    this.panel.iconPath = vscode.Uri.joinPath(context.extensionUri, 'icons', 'nuc-file.svg');
    this.listener = ws.onDidChange.event(() => this.render());
    const relang = onDidChangeLang(() => this.render());
    this.panel.onDidDispose(() => {
      WelcomePanel.current = undefined;
      this.listener.dispose();
      relang.dispose();
      // closed by the user while the onboarding goes on: after the tour it moves to the AI services; at any step their
      // set-up is offered (the workspace's steps come back at the next start)
      if (this.handedOver || !ws.onboardingActive) return;
      void (ws.onboarding().step === 'tour' ? ws.setOnboarding('services') : Promise.resolve()).then(() => SetupPanel.offer(context));
    });
    this.panel.webview.onDidReceiveMessage((m: { type: string; [k: string]: unknown }) => void this.receive(m));
    void Promise.all(PLATFORMS.map(async (p) => [p, await ws.dialects(p)] as const)).then((all) => ((this.dialects = Object.fromEntries(all)), this.render()));
    this.render();
  }

  static show(context: vscode.ExtensionContext, ws: Workspace): void {
    if (!WelcomePanel.current) WelcomePanel.current = new WelcomePanel(context, ws);
    else WelcomePanel.current.panel.reveal();
  }

  private async receive(m: { type: string; [k: string]: unknown }): Promise<void> {
    const str = (k: string) => (typeof m[k] === 'string' ? (m[k] as string).trim() : '');
    const w = texts(WELCOME_TEXTS);
    const cur = this.ws.workspace();
    switch (m.type) {
      case 'pick': {
        const parent = (await vscode.window.showOpenDialog({ canSelectFolders: true, canSelectFiles: false, title: l10n.t('The folder the workspace goes in'), openLabel: l10n.t('Make the workspace here') }))?.[0]?.fsPath;
        if (parent) void this.panel.webview.postMessage({ type: 'parent', path: parent });
        return;
      }
      case 'create':
        return void (await this.ws.createWorkspace(str('parent') || undefined, str('name') || undefined));
      case 'open':
        return this.ws.openWorkspace(str('root') || undefined);
      case 'addApp':
        return void (await this.ws.addApp(str('name') || undefined, str('platform') || undefined, str('dialect') || undefined));
      case 'project':
        return void (str('root') && this.ws.go(str('root')));
      case 'tool':
        if (str('id') === 'workspace') return void vscode.commands.executeCommand('nuclear.workspace.show');
        return this.ws.openTool(str('id'));
      case 'setup':
        return void vscode.commands.executeCommand('nuclear.ai.setup');
      case 'next': {
        // the tour after the apps; the AI services' set-up after the tour (its page opens, this one closes)
        const to = str('to') === 'services' ? 'services' : 'tour';
        await this.ws.setOnboarding(to);
        if (to === 'services') {
          SetupPanel.show(this.context);
          WelcomePanel.handOver();
        }
        return;
      }
      case 'skip':
        await this.ws.setOnboarding('done');
        return WelcomePanel.handOver();
      case 'startup':
        return void vscode.workspace.getConfiguration().update(WELCOME, m.on === true, vscode.ConfigurationTarget.Global);
      case 'chat': {
        const step = str('step');
        const parent = str('parent'), name = str('name'), app = str('app'), platform = str('platform') || 'backend';
        const text =
          step === 'create'
            ? parent && name
              ? fill(w.chatCreate, path.join(parent, name), name)
              : w.chatCreateAsk
            : step === 'apps'
              ? cur
                ? app
                  ? fill(w.chatApp, cur.root, cur.name, platform, app)
                  : fill(w.chatApps, cur.root, cur.name)
                : w.chatCreateAsk
              : w.chatTour;
        return this.ws.chat(text);
      }
    }
  }

  private render(): void {
    const w = texts(WELCOME_TEXTS);
    const logo = assetUrl(this.panel.webview, this.context.extensionUri, 'icons/icon.svg');
    const cur = this.ws.workspace();
    const keyOf = (id: string) => tools().find((t) => t.id === id)?.key ?? 'Ctrl+Alt+N';
    const chat = (step: string) => (experimental() ? `<button class="chat" data-chat="${step}">💬 ${w.byChat}</button>` : '');
    const step1 = cur
      ? `<p class="ok">✓ <b>${esc(cur.name)}</b> <code>${esc(cur.root)}</code></p>
<p><button class="secondary" id="another">${w.createAnother}</button> <button class="secondary" id="openws">${w.openWs}</button></p>`
      : `<div class="form"><label>${w.parent}<span class="row"><input id="parent" placeholder="${w.parentHint}"><button class="secondary" id="pick">${w.choose}</button></span></label>
<label>${w.wsName}<input id="wsname" placeholder="citofony"></label></div>
<p><button id="create">${w.createWs}</button> <button class="secondary" id="openws">${w.openWs}</button> ${chat('create')}</p>
${this.ws.recent().length ? `<p class="muted">${w.recent}</p>${this.ws.recent().map((r) => `<div class="project" data-open="${esc(r.root)}"><div class="grow"><div class="name">${esc(r.name)}</div><div class="path">${esc(r.root)}</div></div></div>`).join('')}` : ''}`;
    const apps = cur?.apps ?? [];
    // the onboarding's step (src/onboarding.ts): what is next is lit; done once it is finished or skipped
    const at = this.ws.onboarding().step;
    const onboarding = at !== 'done';
    const step2 = cur
      ? `${apps.length ? apps.map((a) => `<div class="project"${a.exists ? ` data-root="${esc(path.join(cur.root, a.folder))}"` : ''}><div class="grow"><div class="name">${esc(a.name)} <span class="muted">${esc(a.platform)} · ${esc(a.dialect ?? '')}</span></div><div class="path">${esc(a.folder)}${a.exists ? '' : ` · ${w.missing}`}</div></div></div>`).join('') : `<p class="muted">${w.noApps}</p>`}
<div class="form"><label>${w.platform}<select id="platform">${PLATFORMS.map((p) => `<option value="${p}">${p}</option>`).join('')}</select></label>
<label>${w.dialect}<select id="dialect"></select></label>
<label>${w.appName}<input id="appname" data-base="${esc(cur.name.replace(/[^A-Za-z0-9_]+/g, '_'))}" placeholder="${esc(cur.name.replace(/[^A-Za-z0-9_]+/g, '_'))}_api"></label></div>
<p><button id="add">${w.addApp}</button> ${chat('apps')}</p>`
      : `<p class="muted">${w.firstWs}</p>`;
    const tour = shown(TOUR, HIDDEN.tools).map((id) => `<div class="card"><b>${(w as Record<string, string>)[`tour.${id}.title`]}</b><p>${(w as Record<string, string>)[`tour.${id}`]}</p><p class="muted"><kbd>${keyOf(id)}</kbd> <a data-tool="${id}">${w.openIt}</a></p></div>`).join('');
    const body = `
<h1><img src="${logo}" alt=""> ${w.welcome}</h1>
<p class="lead">${experimental() ? w.lead3 : w.lead3Plain}</p>
${onboarding ? `<p class="muted">${w.resumes} <a data-skip="1">${w.skip}</a></p>` : ''}
<section class="${(cur ? 'done' : 'now')}"><h2>1 · ${w.step1}</h2><p>${w.step1About}</p>${step1}</section>
<section class="${(!cur ? '' : at === 'apps' || at === 'workspace' ? 'now' : 'done')}"><h2>2 · ${w.step2}</h2><p>${w.step2About}</p>${step2}${cur && (at === 'apps' || at === 'workspace') ? `<p><button class="secondary" data-next="tour">${w.nextTour}</button></p>` : ''}</section>
<section class="${(at === 'tour' ? 'now' : at === 'services' || at === 'done' ? 'done' : '')}"><h2>3 · ${w.step3}</h2><p>${w.step3About} ${chat('tour')}</p><div class="cards">${tour}</div>${onboarding ? `<p><button data-next="services">${w.nextServices}</button></p>` : ''}</section>
<section><h2>${w.aiTitle}</h2><p>${w.aiAbout} <button class="secondary" id="setup">${w.aiSetup}</button></p></section>
<details><summary>${w.keyboard}</summary>
<table>${shortcuts(w).map(([k, d]) => `<tr><td><kbd>${k}</kbd></td><td>${esc(d)}</td></tr>`).join('')}</table>
<p class="muted">${w.keyboardNote}</p></details>
<p><label class="check"><input type="checkbox" id="startup" ${vscode.workspace.getConfiguration().get<boolean>(WELCOME, false) ? 'checked' : ''}> ${w.startupLabel}</label></p>
<script nonce="${this.nonce}">
  const vscode = acquireVsCodeApi();
  const DIALECTS = ${JSON.stringify(this.dialects)};
  const $ = (id) => document.getElementById(id);
  const val = (id) => ($(id) ? $(id).value : '');
  const saved = vscode.getState() || {};
  for (const id of ['parent', 'wsname', 'platform', 'appname']) if ($(id) && saved[id]) $(id).value = saved[id];
  function dialects() {
    if (!$('platform')) return;
    const list = DIALECTS[$('platform').value] || [];
    $('dialect').innerHTML = list.map((d) => '<option>' + d + '</option>').join('');
    if (saved.dialect && list.includes(saved.dialect)) $('dialect').value = saved.dialect;
    // the name offered follows the platform (shop_api, shop_web, shop_app); left empty, it is the one used
    if ($('appname')?.dataset.base) $('appname').placeholder = $('appname').dataset.base + ({ backend: '_api', web: '_web', mobile: '_app' }[$('platform').value] || '_app');
  }
  dialects();
  const keep = () => vscode.setState({ parent: val('parent'), wsname: val('wsname'), platform: val('platform'), dialect: val('dialect'), appname: val('appname') });
  document.addEventListener('input', keep);
  $('platform')?.addEventListener('change', () => { saved.dialect = ''; dialects(); keep(); });
  addEventListener('message', (e) => { if (e.data.type === 'parent') { $('parent').value = e.data.path; keep(); } });
  $('pick')?.addEventListener('click', () => vscode.postMessage({ type: 'pick' }));
  $('create')?.addEventListener('click', () => vscode.postMessage({ type: 'create', parent: val('parent'), name: val('wsname') }));
  $('another')?.addEventListener('click', () => vscode.postMessage({ type: 'create' }));
  $('openws')?.addEventListener('click', () => vscode.postMessage({ type: 'open' }));
  $('add')?.addEventListener('click', () => { vscode.postMessage({ type: 'addApp', platform: val('platform'), dialect: val('dialect'), name: val('appname') || $('appname').placeholder }); $('appname').value = ''; keep(); });
  $('setup').addEventListener('click', () => vscode.postMessage({ type: 'setup' }));
  $('startup').addEventListener('change', (ev) => vscode.postMessage({ type: 'startup', on: ev.target.checked }));
  document.addEventListener('click', (e) => {
    const n = e.target.closest('[data-next]');
    if (n) return vscode.postMessage({ type: 'next', to: n.dataset.next });
    if (e.target.closest('[data-skip]')) return vscode.postMessage({ type: 'skip' });
    const c = e.target.closest('[data-chat]');
    if (c) return vscode.postMessage({ type: 'chat', step: c.dataset.chat, parent: val('parent'), name: val('wsname'), platform: val('platform'), app: val('appname') });
    const t = e.target.closest('[data-tool]');
    if (t) return vscode.postMessage({ type: 'tool', id: t.dataset.tool });
    const o = e.target.closest('[data-open]');
    if (o) return vscode.postMessage({ type: 'open', root: o.dataset.open });
    const p = e.target.closest('[data-root]');
    if (p) vscode.postMessage({ type: 'project', root: p.dataset.root });
  });
</script>`;
    // drawn again only when it changed: a notification elsewhere never resets what the user is typing
    if (body === this.shown) return;
    this.shown = body;
    this.panel.webview.html = page(this.panel.webview, w.welcome, body, this.nonce);
  }
}

/** `{0}`, `{1}`… of a text. */
const fill = (text: string, ...args: string[]): string => text.replace(/\{(\d+)\}/g, (_, i) => args[+i] ?? '');

/** A tool that is not built yet: its page says what it will do, full screen, with its shortcut. */
class ToolPanel {
  private static open = new Map<string, vscode.WebviewPanel>();

  static show(context: vscode.ExtensionContext, tool: Tool): void {
    const existing = ToolPanel.open.get(tool.id);
    if (existing) {
      existing.reveal();
      return;
    }
    const panel = vscode.window.createWebviewPanel(`nuclear.tool.${tool.id}`, tool.label, vscode.ViewColumn.Active, { enableScripts: true, retainContextWhenHidden: true });
    panel.iconPath = vscode.Uri.joinPath(context.extensionUri, 'icons', 'nuc-file.svg');
    ToolPanel.open.set(tool.id, panel);
    panel.webview.onDidReceiveMessage((m: { type: string }) => {
      if (m.type === 'settings') void vscode.commands.executeCommand('workbench.action.openSettings', '@ext:nuclearlang.nuclearlang');
    });
    const localized = localize(panel.webview, () => ToolPanel.html(panel.webview, tools().find((t) => t.id === tool.id) ?? tool));
    panel.onDidDispose(() => (ToolPanel.open.delete(tool.id), localized.dispose()));
  }

  private static html(webview: vscode.Webview, tool: Tool): string {
    const nonce = Math.random().toString(36).slice(2);
    const w = texts(WELCOME_TEXTS);
    const body = `
<h1>${esc(tool.label)}</h1>
<p class="lead">${esc(tool.about)}</p>
<p class="muted">${w.toolShortcut.replace('{0}', tool.key)}</p>
<div class="template">
  <p>${w.toolTemplate}</p>
  <ul>${tool.planned.map((p) => `<li>${esc(p).replace(/`([^`]+)`/g, '<code>$1</code>')}</li>`).join('')}</ul>
  ${tool.id === 'settings' ? `<p><button id="settings">${w.openSettings}</button></p>` : ''}
</div>
<script nonce="${nonce}">
  const vscode = acquireVsCodeApi();
  document.getElementById('settings')?.addEventListener('click', () => vscode.postMessage({ type: 'settings' }));
</script>`;
    return page(webview, tool.label, body, nonce);
  }
}

function esc(s: string): string {
  return s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
}

/** ▷ Serve in the terminal, followed through the lines `nuclear run` appends to the project's log: a progress
 * notification with its steps until the server answers; a failure or a stall shows why, Show the log and Try again. */
function followRun(root: string, name: string, offset: number, again: () => void): void {
  const steps: Record<RunStep, string> = {
    build: l10n.t('Building the project'),
    install: l10n.t('Installing the packages'),
    serve: l10n.t('Starting the server'),
    live: l10n.t('Ready'),
  };
  void vscode.window.withProgress({ location: vscode.ProgressLocation.Notification, title: `${name} · ▷` }, (progress) =>
    new Promise<void>((done) => {
      let finished = false;
      const end = () => {
        if (finished) return;
        finished = true;
        clearInterval(timer);
        done();
      };
      const fail = async (why: string, lines: string[]) => {
        end();
        const log = l10n.t('Show the log');
        const retry = l10n.t('Try again');
        const detail = lines.length ? `\n${lines.join('\n')}` : '';
        const choice = await vscode.window.showErrorMessage(l10n.t('{0} did not start: {1}', name, why) + detail, log, retry);
        if (choice === log) void vscode.window.showTextDocument(vscode.Uri.file(logFile(root)!), { preview: true });
        if (choice === retry) again();
      };
      const launch: Launch<RunStep> = new Launch<RunStep>(
        undefined,
        (l) => progress.report({ message: steps[l.step] }),
        (l) => void fail(l10n.t('it got stuck: {0}', steps[l.step]), reason(l.output)),
        RUN_STALL_MS,
      );
      const follower = new RunFollower(root, launch, (why) => void fail(why, reason(launch.output)), offset);
      let servedAt = 0;
      progress.report({ message: steps.build });
      let asking = false;
      const timer = setInterval(() => {
        follower.poll();
        if (launch.done && !finished && launch.step !== 'live') return; // fail() runs
        if (launch.step === 'live') return end();
        // the server's address answers: ready
        if (launch.step === 'serve' && follower.url && !asking) {
          asking = true;
          fetch(follower.url, { signal: AbortSignal.timeout(2000) })
            .then(() => {
              launch.to('live');
              void vscode.window.showInformationMessage(l10n.t('{0} is ready at {1}', name, follower.url!));
              end();
            })
            .catch(() => undefined)
            .finally(() => (asking = false));
        }
        // a server without an address to ask: running once it has been up a few seconds; its own lines are in the terminal
        if (launch.step === 'serve' && !follower.url) {
          servedAt ||= Date.now();
          if (Date.now() - servedAt > 4000) (launch.to('live'), end());
        }
      }, 700);
    }),
  );
}
