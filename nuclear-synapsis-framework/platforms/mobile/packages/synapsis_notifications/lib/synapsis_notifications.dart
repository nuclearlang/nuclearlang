/// Notifications for Synapsis apps (the `notifications` plugin): local ones, and push through the [PushAdapter] of
/// the project config. Each provider's adapter is a package of its own, so an app carries only the one it uses.
library;

export 'src/adapter.dart';
export 'src/events.dart';
export 'src/manager.dart';
export 'src/notification.dart';
