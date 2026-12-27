---
status: accepted
owner: Julian Molina
updated: 2026-12-27
related: [../../AGENTS.md, ../../../docs/06-runbooks/release.md]
---
# Publishing in the JetBrains Marketplace

Android Studio and IntelliJ install plugins from the same store, <https://plugins.jetbrains.com>. The first upload is
made by hand, by a person with a JetBrains account.

## Before each upload

1. The version is the platform's and is higher than the published one (`resources/META-INF/plugin.xml`).
2. `IDE_HOME=<android-studio> ./build.sh` → `build/nuclearlang-<version>.zip`, of less than 400 MB.
3. JetBrains' [Plugin Verifier](https://github.com/JetBrains/intellij-plugin-verifier/releases) finds no compatibility
   problem and no usage of internal API, which the store refuses (deprecated ones are only told). It does not read Android Studio's folder: give it an IntelliJ IDEA.
   `./verify.sh verifier-cli-<v>-all.jar <intellij-idea>...` runs it on the zip and fails with what the store would refuse.

The workflow `extension-jetbrains` does 2 and 3 on every change that reaches the plugin and in every release; its artifact
`jetbrains` is the zip. The versions of the IDEs and of the verifier are pinned in it, with their SHA-256.

## The first time

1. Sign in at <https://plugins.jetbrains.com> and accept the Developer Agreement.
2. In the account's menu, create the vendor profile (*NuclearLang*, with a site and a contact address).
3. *Upload plugin*: the vendor, the zip, the license, the link to the source code, the tags (*Languages*,
   *Frameworks*), the channel *Stable*.
4. On the plugin's page add the screenshots of `assets/` (`editor`, `run`, `synapsis-device`, `http-connections`: 1600×1000, a
   sample project, no path of a machine), the documentation's link and the text.
5. JetBrains reviews it by hand, usually in a few working days, and writes to the vendor's address. Once approved, it is in
   *Settings > Plugins > Marketplace* of both IDEs.

## The next versions

The release uploads them: on a tag, the job `jetbrains-marketplace` of `.github/workflows/release.yml` sends the zip. It needs, once,
after the first version is approved, the token the account gives in *My Tokens*, as a secret of the repository
(`gh` asks for the value; it is never written in a file or in a command):

```sh
gh secret set JETBRAINS_TOKEN -R nuclearlang/nuclearlang
```

Without the secret the job says so and uploads nothing. A failed upload never fails the release: `after-release.sh` tells it.
By hand, the same call:

```sh
curl -H "Authorization: Bearer $JETBRAINS_TOKEN" -F xmlId=dev.nuclearlang -F file=@build/nuclearlang-<version>.zip \
  https://plugins.jetbrains.com/api/updates/upload
```

Each version is reviewed too. The store signs what it serves; a signature of our own is optional (*Marketplace ZIP
Signer*).
