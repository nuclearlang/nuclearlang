import 'package:synapsis/synapsis.dart';
import 'package:synapsis_notifications/synapsis_notifications.dart';

/// What the whole app does with a push, whatever its provider.
class PushComponent {
  void registered(PushTokenChanged event) {
    // here the token goes to the backend that sends the notifications
    Log.i(
      'this device has a push token',
      at: 'app › component › PushComponent.registered · shared/components/push_component.nuc:6',
    );
  }

  void received(NotificationReceived event) {
    Log.i(
      'push: ${event.notification.title}',
      at: 'app › component › PushComponent.received · shared/components/push_component.nuc:10',
    );
  }
}
