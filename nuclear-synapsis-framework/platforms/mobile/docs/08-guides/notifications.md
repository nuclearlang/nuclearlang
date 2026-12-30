# Notifications: push and local

The `notifications` plugin shows and schedules notifications on the device and receives push. It works as a database
does in a backend: the app's code calls `NotificationManager`, and the provider behind it is a connection of the
project config. Changing the provider changes two lines. An app that does not enable a plugin does not carry it.

The example of this guide is `examples/examples-flutter-dialect/notifications_app`.

## 1. Choose a provider

Enable one plugin in `config.nuc` and list its connection. `NotificationManager()` always goes in `globals`.

| Provider | Plugin | Connection |
|---|---|---|
| none: local and scheduled only | `notifications` | |
| Firebase Cloud Messaging | `firebasePush` | `FirebasePush()` |
| Amazon SNS | `awsPush` | `AwsPush()` |
| OneSignal | `oneSignalPush` | `OneSignalPush(appId = "...")` |
| Airship | `airshipPush` | `AirshipPush(appKey = "...", appSecret = "...")` |
| Pushwoosh | `pushwooshPush` | `PushwooshPush(appCode = "...")` |

```nuclear
appConfig ProjectConfig
  connections: Connection[] = [FirebasePush()]
  globals: Global[] = [Events(), NotificationManager(channel = "Orders")]
```

Firebase, SNS, Airship and Pushwoosh deliver on Android through a Firebase project. Its values go in `config.nuc`,
from *Project settings > Your apps* of the Firebase console. They identify the app and are not secrets:

```nuclear
plugins(firebasePush = true)
firebase(
  projectId = "my-shop",
  senderId = "123456789012",
  androidAppId = "1:123456789012:android:0123456789abcdef",
  androidApiKey = "your-android-api-key",
  iosAppId = "1:123456789012:ios:0123456789abcdef",
  iosApiKey = "your-ios-api-key",
)
```

The build writes everything native: the permission, the receivers, the SDK levels, the Firebase values and the push
entitlement of iOS. There is no `google-services.json` to copy and nothing to edit in `build/app`. For iOS, upload your
Apple push key (`.p8`) to the provider and enable *Push Notifications* for the app's identifier.

## 2. Show and schedule

A use case takes the manager:

```nuclear
usecase AddReminderUseCase
  (notifications: NotificationManager)

  exec(id: int, text: string) Result<string, boolean>
    note = AppNotification(id = id, title = "Reminder", body = text, route = "/reminder/${id}")
    ~notifications.schedule(note, DateTime.now().add(Duration(minutes = 10)))
    Ok(true)
```

- `show(note)` now; `schedule(note, at, repeat = Repeat.daily)` later, also with the app closed or the phone started
  again; `scheduled()`, `cancel(id)`, `cancelAll()`. A notification with the same `id` replaces the other.
- Android groups scheduled notifications to save battery: one can come some minutes late.
- `route` is the screen that opens with a tap, over the current one and with its own guards.

## 3. Receive

Ask for the permission when the user can see why, not when the app starts: `~notifications.requestPermission()`.
`subscribe("news")` and `unsubscribe("news")` are the provider's topics or tags; `token()` is this device's token. They
need the provider: with no network they throw, so a use case catches it and answers an `Err`.

What arrives is an event, the same for every provider:

```nuclear
component PushComponent
  @on(PushTokenChanged)
  changed(event: PushTokenChanged) void
    Log.i("send event.token to the backend")

  @on(NotificationReceived)
  received(event: NotificationReceived) void
    Log.i(event.notification.title)
```

`NotificationOpened` is a tap. A push says its screen in its data: `{"route": "/orders/7"}`.

With the app closed, a library that shows something at once (an incoming call) runs a function of yours in the
background. It is a function of a file, marked so the release build keeps it: `@pragma("vm:entry-point")` above it.
On iOS add what the app does while closed: `background(remoteNotification = true)`, or `voip` for calls, in
`config.nuc`.

### Amazon SNS

`AwsPush` never holds AWS credentials. It gives your backend the device's token, and the backend creates the SNS
endpoint: `POST push/devices` with `{token, platform}`, and `POST` or `DELETE push/devices/topics/<topic>` with
`{token}`. `AwsPush(connection = "api", path = "push/devices")` chooses the `Http` connection and the path.

It registers the device by itself when the app starts, when the token changes and when a session starts. When the route
asks for more, or takes devices only from a session, turn that off with `AwsPush(automatic = false)` and call
`register(null, { "session": session })` when the app has what the route needs: the map goes in the URL.

## 4. Another provider

A class that extends `PushAdapter` and is listed in `connections`: `start(listener)`, `requestPermission()`, `token()`,
`subscribe(topic)`, `unsubscribe(topic)`, `stop()`. It calls `listener.received`, `listener.opened` and
`listener.tokenChanged`. The rest of the app does not change.

## 5. Test

In a test nothing reaches the device or the provider. `NotificationsTest` plays the user and the provider:

```nuclear
PushTest
  @test("a push that arrives with the app open is shown")
  received()
    NotificationsTest.receive(AppNotification(id = 1, title = "Sale"))
    expect(NotificationsTest.shown.first.title, "Sale")
```

Also `NotificationsTest.tap(note)`, `NotificationsTest.topics` and `NotificationsTest.granted = false`.
