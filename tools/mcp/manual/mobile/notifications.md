---
id: mobile/notifications
title: "push (Firebase, AWS SNS, OneSignal, Airship, Pushwoosh) and local notifications"
kinds: [notifications, push, firebase, fcm, aws, sns, onesignal, airship, pushwoosh, reminder]
budget: 4000
---
# Notifications

Off until the project enables them, and one provider at most: enable only what the user asked for (local ones need no
provider). Which provider? Ask the user; with none chosen, Firebase.

## 1. `config.nuc` and the project config

| Provider | `plugins(...)` | In `connections` |
|---|---|---|
| none: local, scheduled | `notifications = true` | — |
| Firebase | `firebasePush = true` | `FirebasePush()` |
| Amazon SNS | `awsPush = true` | `AwsPush()` |
| OneSignal | `oneSignalPush = true` | `OneSignalPush(appId = env("ONESIGNAL_APP", ""))` |
| Airship | `airshipPush = true` | `AirshipPush(appKey = "...", appSecret = "...")` |
| Pushwoosh | `pushwooshPush = true` | `PushwooshPush(appCode = "...")` |

`NotificationManager()` goes in `globals` always. All but OneSignal deliver on Android through a Firebase project:
`firebase(projectId = "...", senderId = "...", androidAppId = "...", androidApiKey = "...", iosAppId = "...",
iosApiKey = "...")` in `config.nuc` (Firebase console, Project settings; the user gives them; none is a secret, and
no `google-services.json` is needed). The build writes everything native: permissions, receivers, SDK levels, the push
entitlement. Never put a server key or AWS credentials in the app.

```nuclear
appConfig ProjectConfig
  connections: Connection[] = [FirebasePush()]
  globals: Global[] = [Events(), NotificationManager(channel = "Orders")]
```

## 2. Use it: a use case takes `NotificationManager`

```nuclear
usecase RemindUseCase
  (notifications: NotificationManager)

  exec(id: int, text: string) Result<string, boolean>
    if not ~notifications.requestPermission()
      return Err("Notifications are off")
    note = AppNotification(id = id, title = "Reminder", body = text, route = "/reminder/${id}")
    ~notifications.schedule(note, DateTime.now().add(Duration(minutes = 5)))
    Ok(true)
```

- `show(note)`, `schedule(note, at, repeat = Repeat.daily)`, `scheduled()`, `cancel(id)`, `cancelAll()`; the same `id`
  replaces. Android may show a scheduled one up to minutes later.
- `token()` (null until there is one), `subscribe(topic)`, `unsubscribe(topic)`: they fail with no network: `try` and
  an `Err`. `requestPermission()` when the user sees why, never at the start.
- `route`: the screen a tap opens (over the current one, with its guards). A push carries it in its data: `route`.

## 3. React to a push: a global `component`

```nuclear
component PushComponent
  @on(PushTokenChanged)
  changed(event: PushTokenChanged) void
    Log.i("send event.token to the backend that sends the pushes")

  @on(NotificationReceived)
  received(event: NotificationReceived) void
    Log.i(event.notification.title)
```

Also `NotificationOpened`. `AwsPush` calls your backend itself: `POST push/devices` `{token, platform}`, and `POST` /
`DELETE push/devices/topics/<topic>` `{token}`; the backend creates the SNS endpoint with its own credentials.
`AwsPush(automatic = false)`: the app registers, with `register(null, { "session": session })` (the map goes in the URL).

## 4. Test

`NotificationsTest.shown`, `.topics`, `.granted = false`, `.receive(note)`, `.tap(note)`: nothing reaches the device.
On a device: the release build. A real push needs the user's own account and, on iOS, their Apple push key.

Another provider: a class that extends `PushAdapter`, in `connections`. Server side: the skill `notifications`.
