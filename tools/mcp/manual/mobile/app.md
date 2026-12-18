---
id: mobile/app
title: "the app itself (mobile): main.nuc, the Material 3 theme, the splash, tabs (shell), dialogs, confirm, toasts"
kinds: [app, main, theme, splash, shell, tabs, dialog, popup]
budget: 3200
---
# The app: start, theme, splash, tabs, dialogs

`main.nuc` starts Synapsis, then the app; `appRouter` has every `@screen`. The theme is the toolkit's
(`ThemeData`, Material 3: `defs_show` for its parameters).

```nuclear
main() void
  ~startSynapsis()
  runApp(App())

stateless App
  build(context: BuildContext) Widget
    MaterialApp.router(
      title = "shared.app.title".tr(),
      theme = ThemeData(useMaterial3 = true, colorSchemeSeed = Colors.indigo),
      darkTheme = ThemeData(useMaterial3 = true, colorSchemeSeed = Colors.indigo, brightness = Brightness.dark),
      locale = Translations.locale,
      supportedLocales = Translations.supportedLocales,
      localizationsDelegates = Translations.delegates,
      routerConfig = appRouter,
    )
```

**Splash**: one screen with `@splash` (its route becomes the first one; the native splash gets the same color and
image). `SplashScreen` shows `child` at least `minDuration` while `onLoad` prepares the app, then goes to `next`.

```nuclear
@screen(route = "/start")
@splash(color = "#3f51b5")
stateless StartScreen
  build(context: BuildContext) Widget
    SplashScreen(
      next = UsersScreen(),
      minDuration = Duration(seconds = 2),
      onLoad = () => ~Future.delayed(Duration(milliseconds = 300)),
      child = Scaffold(backgroundColor = Color(0xff3f51b5), body = Center(child = Icon(Icons.people, size = 96))),
    )
```

**Tabs**: screens with `shell = { widget: MainShell, tab: n }` are the tabs of a widget that gets their navigator
(each tab keeps its stack).

```nuclear
stateless MainShell(navigator: StatefulNavigationShell)
  build(context: BuildContext) Widget
    Scaffold(
      body = navigator,
      bottomNavigationBar = NavigationBar(
        selectedIndex = navigator.currentIndex,
        onDestinationSelected = (index) => navigator.goBranch(index),
        destinations = [
          NavigationDestination(icon = Icon(Icons.people), label = "shared.tabs.users".tr()),
          NavigationDestination(icon = Icon(Icons.settings), label = "shared.tabs.settings".tr()),
        ],
      ),
    )
```

**Dialogs and popups** (types `info`, `success`, `warning`, `danger`; Accept and Close come translated):

| Write | For |
|---|---|
| `ok = ~Popups.confirm(context, title, message)` | a yes / no (a delete): `true` on accept |
| `SynapsisDialog.danger(header = Text(t), child = Text(m), onAccept = () => ...).show(context)` | a dialog with Close and Accept |
| `Popups.toast(context, message, type = PopupType.success)` | a short message that goes away |
| `Popups.snackbar(context, message, type, action, onAction)` | a snack bar of the `Scaffold` |
| `Popups.alert(context, title, message)`, `Popups.loading(context, task)` | a message; a block while a task runs |

Texts: `"<component>.<screen>.<key>".tr()` from `assets/i18n/<locale>/<component>.json` (`shared` for the app's).
