# synapsis_genkit

AI for Flutter apps with [Genkit](https://pub.dev/packages/genkit): chats with memory, tools and streaming, typed flows,
structured output, search by meaning and flows of a Genkit server. It is part of [synapsis](https://pub.dev/packages/synapsis), the Flutter runtime of
[NuclearLang](https://nuclearlang.github.io), the language that becomes TypeScript, Dart and Python.

**[Website](https://nuclearlang.github.io)** ·
**[Guide](https://nuclearlang.github.io/mobile/guide/genkit)** ·
**[Repository](https://github.com/nuclearlang/nuclearlang)** ·
**[Issues](https://github.com/nuclearlang/nuclearlang/issues)**

## Use it

```sh
flutter pub add synapsis_genkit genkit_google_genai
```

Start it once with the models of your provider, then write a chat:

```dart
import 'package:genkit_google_genai/genkit_google_genai.dart';
import 'package:synapsis_genkit/synapsis_genkit.dart';

class Assistant extends Chat {
  @override
  String get prompt => 'You are a helpful assistant. Be brief.';
}

Future<void> ask() async {
  SynapsisGenkit.start(
    plugins: [googleAI(apiKey: const String.fromEnvironment('GEMINI_API_KEY'))],
    models: {'': googleAI.gemini('gemini-flash-latest')},
  );
  final chat = Assistant();
  await for (final piece in chat.stream('Hi')) {
    print(piece);
  }
}
```

A key written in an app can be read by anyone who has the app: for production use Firebase AI Logic or a flow on your
server.

| Class | What it is |
|---|---|
| `Chat` | a conversation: its prompt, its history, `send` and `stream` |
| `ChatController` | the messages of a chat for a screen |
| `Tools` | the functions a model can call |
| `GenkitFlow<I, O>` | an AI operation with a typed input and output |
| `Knowledge` | texts searched by meaning (in memory) |
| `RemoteFlows` | the flows of a Genkit server |

`package:synapsis_genkit/testing.dart` has `startFakeGenkit`, a model of fixed answers for tests.

In an app made with NuclearLang, `plugins(genkit = true, googleAI = true)` in `config.nuc` writes the start for you.

## License

Apache-2.0
