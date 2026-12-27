---
status: accepted
date: 2026-12-27
deciders: Julian Molina
---
# ADR-0008: Notifications are a manager with a provider's adapter among the connections, and every provider is a plugin

## Context and problem
An app needs local and push notifications. Push has many providers (Firebase, Amazon, OneSignal, Airship, Pushwoosh),
each with its SDK, its native settings and its names. The app's Nuclear must not change with the provider, and an app
must not carry one the user did not choose.

## Decision
1. **`NotificationManager` is a global** of the project config: permission, token, topics, show, schedule, cancel.
2. **A provider is a `PushAdapter`, a connection** of the project config, as a database is in a backend. The manager
   uses the first one. A project writes its own by extending the class.
3. **Each provider is a plugin and a package of its own**, off by default. `awsPush` shares Firebase's package: SNS
   delivers through Firebase, and Amazon Pinpoint closed on 2026-10-30.
4. **What arrives is an event** (`NotificationReceived`, `NotificationOpened`, `PushTokenChanged`), the same for all.
   A route opens over the current screen and passes its guards; only a path of the app is opened.
5. **What a plugin needs in the native projects is data of the dialect** (`[project.plugins.<name>.native]`), written
   by the CLI at every build and taken out with the plugin. The Firebase values are `firebase(...)` in `config.nuc`:
   Android reads them as resources, with no Gradle plugin and no `google-services.json`; iOS gets them in the code.
6. **No credential of a provider's server is in an app**: `AwsPush` gives the token to the backend.

## Options considered
1. One package with every SDK: each app would carry them all, and their native requirements.
2. `flutterfire configure`: another tool, an account signed in on the machine and files outside Nuclear.
3. Braze: its iOS side needs Swift in the app's delegate, which Nuclear cannot declare. Left out.
4. Exact alarms: Android gives them only to clocks and calendars, with a permission of their own.

## Consequences
- Positive: a provider is changed in two lines; an app with none has no trace of them.
- Negative: a scheduled notification can come some minutes late on Android; the small icon is the app's icon; the
  Firebase values are the same in every environment.

## References
- [The guide](../08-guides/notifications.md), [the classes](../07-reference/synapsis.md), [projects.md §3.3](../../../../../nuclearlang/docs/07-reference/projects.md).
