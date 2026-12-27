import 'package:flutter/material.dart';
import 'package:synapsis_genkit/synapsis_genkit.dart';
// a model that answers fixed texts: this example runs with no key and no network
import 'package:synapsis_genkit/testing.dart';

class Assistant extends Chat {
  @override
  String get prompt => 'You are a helpful assistant. Be brief.';
}

void main() {
  startFakeGenkit(['Hello! How can I help?']);
  runApp(MaterialApp(home: ChatScreen(Assistant())));
}

class ChatScreen extends StatelessWidget {
  const ChatScreen(this.chat, {super.key});

  final Chat chat;

  @override
  Widget build(BuildContext context) => Scaffold(
    body: Center(
      child: FutureBuilder(
        future: chat.history.isEmpty ? chat.send('Hi') : null,
        builder: (context, answer) => Text(answer.data ?? '...'),
      ),
    ),
  );
}
