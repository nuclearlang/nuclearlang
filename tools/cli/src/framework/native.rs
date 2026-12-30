//! What a mobile project's config.nuc asks of the native projects of the app, written in them at every build: the
//! identifier of `app(id = ...)`, the name of `app(title = ...)`, the `permissions(...)`, the modes of `background(...)`, and what the packages of the enabled plugins need (`[project.plugins.<name>.native]`: SDK
//! levels, receivers, resources, the push entitlement). What the build wrote carries a marker, so a permission or a
//! plugin taken out of config.nuc leaves the app at the next build.

use nuclear_dialect::{Dialect, NativePlugin};
use nuclear_transpile::project;
use std::path::{Path, PathBuf};

const SECTION: &str = "permissions";
const BACKGROUND: &str = "background";
const MARK: &str = "<!-- permissions of config.nuc -->";
const ANDROID: &str = "android/app/src/main/AndroidManifest.xml";
const IOS: &str = "ios/Runner/Info.plist";
const GRADLE: [&str; 2] = ["android/app/build.gradle.kts", "android/app/build.gradle"];
const GRADLE_MARK: &str = "// plugins of config.nuc";
const STRINGS: &str = "android/app/src/main/res/values/nuclear_plugins.xml";
/// Flutter's Gradle plugin reads it in a release build.
const KEEP: &str = "android/app/proguard-rules.pro";
const DELEGATE: &str = "ios/Runner/AppDelegate.swift";
const ENTITLEMENTS: &str = "ios/Runner/Runner.entitlements";
const XCODE: &str = "ios/Runner.xcodeproj/project.pbxproj";
/// The other files that name the app's identifier, in Xcode's form (`PRODUCT_BUNDLE_IDENTIFIER = ...`).
const MACOS: [&str; 2] = ["macos/Runner/Configs/AppInfo.xcconfig", "macos/Runner.xcodeproj/project.pbxproj"];
const LINUX: &str = "linux/CMakeLists.txt";
/// The app's Android code, by language.
const SOURCES: [&str; 2] = ["android/app/src/main/kotlin", "android/app/src/main/java"];
/// Kotlin's own words that Java lets be a package's name (`in.mycompany.myapp`): written between back-ticks.
const KOTLIN_WORDS: [&str; 10] = ["as", "fun", "in", "is", "object", "typealias", "typeof", "val", "var", "when"];

/// Writes the project's permissions (and always the network's: every app has its connection manager) in the app.
pub fn write(root: &Path, app: &Path, d: &Dialect) -> Result<(), String> {
    if let Some(id) = project::app_id(root, d) {
        identifier(app, &id)?;
    }
    if let Some(title) = project::manifest_value(root, d, "app", "title").filter(|t| !t.trim().is_empty()) {
        edit(&app.join(ANDROID), |text| android_title(text, &title))?;
        edit(&app.join(IOS), |text| ios_title(text, &title))?;
    }
    let Some(known) = d.project.manifest.as_ref().map(|m| &m.permissions).filter(|p| !p.is_empty()) else {
        return Ok(());
    };
    let mut options = project::manifest_options(root, d);
    let values = options.remove(SECTION).unwrap_or_default();
    let words = &d.project.manifest.as_ref().expect("the permissions are the manifest's").background;
    let asked_modes = options.remove(BACKGROUND).unwrap_or_default().into_iter().filter(|(_, on, _)| on == "true");
    let modes: Vec<String> = asked_modes.filter_map(|(word, ..)| words.get(&word).cloned()).collect();
    let enabled = project::enabled_plugins(root, d);
    let plugins: Vec<&NativePlugin> = d.project.with_requires(&enabled).into_iter().map(|p| &p.native).collect();
    let mut asked: Vec<(String, String)> = vec![("internet".into(), String::new())];
    let mut cleartext = false;
    for (name, value, _) in values {
        if name == "cleartext" {
            cleartext = value == "true";
        } else {
            asked.push((name, value));
        }
    }
    let mut names: Vec<String> =
        asked.iter().flat_map(|(n, _)| known.get(n).map(|p| p.android.clone()).unwrap_or_default()).collect();
    for name in plugins.iter().flat_map(|p| &p.android_permissions) {
        if !names.contains(name) {
            names.push(name.clone());
        }
    }
    let android: Vec<String> = names
        .iter()
        .map(|name| format!("    <uses-permission android:name=\"{name}\"/>{MARK}"))
        .collect();
    let ios: Vec<String> = asked
        .iter()
        .filter_map(|(n, why)| Some((known.get(n).map(|p| p.ios.as_str()).filter(|k| !k.is_empty())?, why)))
        .map(|(key, why)| format!("\t<key>{key}</key>{MARK}\n\t<string>{}</string>{MARK}", xml(why)))
        .chain(cleartext.then(|| {
            format!("\t<key>NSAppTransportSecurity</key>{MARK}\n\t<dict><key>NSAllowsArbitraryLoads</key><true/></dict>{MARK}")
        }))
        .chain(background(&plugins, &modes))
        .collect();
    let application: Vec<String> =
        plugins.iter().flat_map(|p| p.android_application.lines()).map(|l| format!("        {l}{MARK}")).collect();
    edit(&app.join(ANDROID), |text| android_manifest(text, &android, &application, cleartext))?;
    edit(&app.join(IOS), |text| info_plist(text, &ios))?;
    for file in GRADLE {
        edit(&app.join(file), |text| gradle(text, &plugins, file.ends_with(".kts")))?;
    }
    let setting = |path: &str| {
        let (section, name) = path.split_once('.')?;
        options.get(section)?.iter().find(|(n, ..)| n == name).map(|(_, value, _)| value.clone())
    };
    owned(&app.join(STRINGS), strings(&plugins, setting))?;
    owned(&app.join(KEEP), keep(&plugins))?;
    edit(&app.join(DELEGATE), |text| app_delegate(text, &plugins))?;
    let push = plugins.iter().any(|p| p.ios_push);
    owned(&app.join(ENTITLEMENTS), push.then(|| ENTITLEMENTS_XML.to_string()))?;
    let min_ios = plugins.iter().map(|p| p.min_ios).max().unwrap_or_default();
    edit(&app.join(XCODE), |text| xcode(text, push, min_ios))
}

/// The app's identifier wherever its native projects name it. Without `app(id = ...)` they keep the one they have.
fn identifier(app: &Path, id: &str) -> Result<(), String> {
    for file in GRADLE {
        edit(&app.join(file), |text| gradle_id(text, id))?;
    }
    for sources in SOURCES {
        main_activity(&app.join(sources), id)?;
    }
    for file in std::iter::once(XCODE).chain(MACOS) {
        edit(&app.join(file), |text| bundle_id(text, id))?;
    }
    edit(&app.join(LINUX), |text| quoted(text, |line| line.starts_with("set(APPLICATION_ID "), id))
}

/// The name under the icon. Without `app(title = ...)` the app keeps the one it has.
fn android_title(text: &str, title: &str) -> String {
    let title = xml(title).replace('\\', "\\\\").replace('"', "&quot;");
    quoted(text, |line| line.starts_with("android:label="), &title)
}

fn ios_title(text: &str, title: &str) -> String {
    const KEY: &str = "<key>CFBundleDisplayName</key>";
    let value = text.find(KEY).and_then(|key| {
        let open = key + text[key..].find("<string>")? + "<string>".len();
        Some((open, open + text[open..].find("</string>")?))
    });
    value.map_or_else(|| text.to_string(), |(from, to)| format!("{}{}{}", &text[..from], xml(title), &text[to..]))
}

fn gradle_id(text: &str, id: &str) -> String {
    let names = |line: &str| matches!(line.split([' ', '=']).next(), Some("namespace" | "applicationId"));
    quoted(text, names, id)
}

/// The first text between quotes of the lines `named` picks (seen without their indentation) is `value`.
fn quoted(text: &str, named: impl Fn(&str) -> bool, value: &str) -> String {
    let line = |line: &str| {
        let open = named(line.trim_start()).then(|| line.find(['"', '\''])).flatten()?;
        let close = open + 1 + line[open + 1..].find(&line[open..=open])?;
        Some(format!("{}{value}{}", &line[..=open], &line[close..]))
    };
    text.split_inclusive('\n').map(|l| line(l).unwrap_or_else(|| l.to_string())).collect()
}

/// `PRODUCT_BUNDLE_IDENTIFIER = <id>;`: the app's, and what hangs from it (`<id>.RunnerTests`, an extension's) with it.
fn bundle_id(text: &str, id: &str) -> String {
    const KEY: &str = "PRODUCT_BUNDLE_IDENTIFIER = ";
    fn value(line: &str) -> Option<&str> {
        Some(line.trim().strip_prefix(KEY)?.trim_end_matches(';').trim_matches('"'))
    }
    // the one its tests hang from: macOS's project names only theirs, and another target may have one of its own
    let tests = text.lines().filter_map(value).find_map(|v| v.strip_suffix(".RunnerTests"));
    let Some(old) = tests.or_else(|| text.lines().filter_map(value).min_by_key(|v| v.len())) else {
        return text.to_string();
    };
    let line = |line: &str| {
        let now = value(line)?;
        let rest = now.strip_prefix(old).filter(|r| r.is_empty() || r.starts_with('.'))?;
        Some(line.replacen(now, &format!("{id}{rest}"), 1))
    };
    text.split_inclusive('\n').map(|l| line(l).unwrap_or_else(|| l.to_string())).collect()
}

/// `MainActivity` in the package of the identifier (the manifest names it relative to the namespace), in its folder.
fn main_activity(sources: &Path, id: &str) -> Result<(), String> {
    let Some(from) = find_main_activity(sources) else { return Ok(()) };
    let folder = id.split('.').fold(sources.to_path_buf(), |path, part| path.join(part));
    let to = folder.join(from.file_name().expect("a file has a name"));
    let kotlin = from.extension().is_some_and(|e| e == "kt");
    let part = |p: &str| if kotlin && KOTLIN_WORDS.contains(&p) { format!("`{p}`") } else { p.to_string() };
    let package = id.split('.').map(part).collect::<Vec<_>>().join(".");
    edit(&from, |text| {
        let line = |l: &str| match l.trim_end().strip_prefix("package ") {
            Some(old) => l.replacen(old.trim_end_matches(';'), &package, 1),
            None => l.to_string(),
        };
        text.split_inclusive('\n').map(line).collect()
    })?;
    if from == to {
        return Ok(());
    }
    let failed = |e: std::io::Error| format!("{}: {e}", to.display());
    std::fs::create_dir_all(&folder).map_err(failed)?;
    std::fs::rename(&from, &to).map_err(failed)?;
    // the old package's folders, while they are empty
    let mut old = from.parent();
    while let Some(dir) = old.filter(|d| *d != sources && std::fs::remove_dir(d).is_ok()) {
        old = dir.parent();
    }
    Ok(())
}

fn find_main_activity(dir: &Path) -> Option<PathBuf> {
    let entries: Vec<PathBuf> = std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).collect();
    let own = entries.iter().find(|p| p.is_file() && p.file_stem().is_some_and(|s| s == "MainActivity"));
    own.cloned().or_else(|| entries.iter().filter(|p| p.is_dir()).find_map(|p| find_main_activity(p)))
}

/// `Info.plist`'s background modes, once each: the plugins' and the ones of `background(...)`.
fn background(plugins: &[&NativePlugin], asked: &[String]) -> Option<String> {
    let mut modes: Vec<&String> = plugins.iter().flat_map(|p| &p.ios_background).chain(asked).collect();
    modes.sort();
    modes.dedup();
    let list: String = modes.iter().map(|m| format!("<string>{m}</string>")).collect();
    (!modes.is_empty()).then(|| format!("\t<key>UIBackgroundModes</key>{MARK}\n\t<array>{list}</array>{MARK}"))
}

/// A second `android { }` block after the app's own: Gradle applies both, and the last value stays.
fn gradle(text: &str, plugins: &[&NativePlugin], kotlin: bool) -> String {
    let mut out = without(text, GRADLE_MARK);
    let compile = plugins.iter().map(|p| p.compile_sdk).max().unwrap_or_default();
    let min = plugins.iter().map(|p| p.min_sdk).max().unwrap_or_default();
    let desugaring = plugins.iter().map(|p| p.desugaring.as_str()).find(|d| !d.is_empty());
    let mut lines = Vec::new();
    if compile > 0 {
        lines.push(format!("android {{ compileSdk = Math.max(flutter.compileSdkVersion, {compile}) }}"));
    }
    if min > 0 {
        lines.push(format!("android {{ defaultConfig {{ minSdk = Math.max(flutter.minSdkVersion, {min}) }} }}"));
    }
    if let Some(library) = desugaring {
        let flag = if kotlin { "isCoreLibraryDesugaringEnabled" } else { "coreLibraryDesugaringEnabled" };
        lines.push(format!("android {{ compileOptions {{ {flag} = true }} }}"));
        lines.push(format!("dependencies {{ coreLibraryDesugaring(\"{library}\") }}"));
    }
    for line in lines {
        out.push_str(&format!("{line} {GRADLE_MARK}\n"));
    }
    out
}

/// The string resources of the plugins whose setting config.nuc has (`firebase(...)`); none, no file.
fn strings(plugins: &[&NativePlugin], setting: impl Fn(&str) -> Option<String>) -> Option<String> {
    let mut lines: Vec<String> = plugins
        .iter()
        .flat_map(|p| &p.android_strings)
        .filter_map(|(name, from)| {
            // a quote or an apostrophe of a resource is escaped
            let value = xml(&setting(from)?).replace('\\', "\\\\").replace('\'', "\\'").replace('"', "\\\"");
            Some(format!("    <string name=\"{name}\" translatable=\"false\">{value}</string>\n"))
        })
        .collect();
    lines.sort();
    lines.dedup();
    (!lines.is_empty()).then(|| {
        format!("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<!-- Generated from config.nuc. -->\n<resources>\n{}</resources>\n", lines.concat())
    })
}

/// The rules that keep what the optimizer of a release build takes out and a plugin's SDK needs; none, no file.
fn keep(plugins: &[&NativePlugin]) -> Option<String> {
    let mut rules: Vec<&str> = plugins.iter().flat_map(|p| &p.android_keep).map(String::as_str).collect();
    rules.sort();
    rules.dedup();
    (!rules.is_empty()).then(|| format!("# Generated from config.nuc.\n{}\n", rules.join("\n")))
}

fn app_delegate(text: &str, plugins: &[&NativePlugin]) -> String {
    let mut out = without(text, GRADLE_MARK);
    let lines: String = plugins
        .iter()
        .filter(|p| !p.ios_launch.is_empty())
        .map(|p| format!("    {} {GRADLE_MARK}\n", p.ios_launch))
        .collect();
    if let Some(at) = out.find("return super.application(application, didFinishLaunchingWithOptions") {
        let start = out[..at].rfind('\n').map_or(0, |i| i + 1);
        out.insert_str(start, &lines);
    }
    out
}

/// `development` is what Xcode signs a build with; it writes `production` itself when it exports to the store.
const ENTITLEMENTS_XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<!-- Generated from config.nuc. -->
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>aps-environment</key>
	<string>development</string>
</dict>
</plist>
"#;

/// The entitlements of the app's target (beside its Info.plist), and a deployment target of at least `min_ios`.
/// The version is only raised: a plugin turned off leaves it.
fn xcode(text: &str, push: bool, min_ios: u32) -> String {
    const LINE: &str = "CODE_SIGN_ENTITLEMENTS = Runner/Runner.entitlements;";
    let mut out = String::with_capacity(text.len());
    // an app with its own entitlements keeps them
    let own = text.lines().any(|l| l.contains("CODE_SIGN_ENTITLEMENTS") && !l.trim().eq(LINE));
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim();
        if trimmed == LINE {
            continue;
        }
        let version = trimmed.strip_prefix("IPHONEOS_DEPLOYMENT_TARGET = ").and_then(|v| v.strip_suffix(';'));
        match version.and_then(|v| v.split('.').next()?.parse::<u32>().ok()) {
            Some(major) if major < min_ios => {
                out.push_str(&line.replace(trimmed, &format!("IPHONEOS_DEPLOYMENT_TARGET = {min_ios}.0;")));
            }
            _ => out.push_str(line),
        }
        if push && !own && trimmed == "INFOPLIST_FILE = Runner/Info.plist;" {
            out.push_str(&line.replace(trimmed, LINE));
        }
    }
    out
}

/// Writes a file that is only the build's, or takes away the one a build wrote.
fn owned(path: &Path, content: Option<String>) -> Result<(), String> {
    const HEADER: &str = "Generated from config.nuc.";
    let now = std::fs::read_to_string(path).ok();
    if now.as_deref().is_some_and(|t| !t.contains(HEADER)) {
        return Ok(()); // the user's own file
    }
    let result = match content {
        Some(new) if now.as_deref() != Some(&new) && path.parent().is_some_and(Path::exists) => std::fs::write(path, new),
        None if now.is_some() => std::fs::remove_file(path),
        _ => Ok(()),
    };
    result.map_err(|e| format!("{}: {e}", path.display()))
}

fn edit(path: &Path, f: impl Fn(&str) -> String) -> Result<(), String> {
    let Ok(text) = std::fs::read_to_string(path) else { return Ok(()) };
    let new = f(&text);
    if new != text {
        std::fs::write(path, new).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(())
}

fn without_marked(text: &str) -> String {
    without(text, MARK)
}

fn without(text: &str, mark: &str) -> String {
    let lines: Vec<&str> = text.lines().filter(|l| !l.ends_with(mark)).collect();
    lines.join("\n") + if text.ends_with('\n') { "\n" } else { "" }
}

fn android_manifest(text: &str, permissions: &[String], application: &[String], cleartext: bool) -> String {
    let mut out = without_marked(text);
    let attr = " android:usesCleartextTraffic=\"true\"";
    out = out.replacen(attr, "", 1);
    if cleartext && let Some(at) = out.find("<application") {
        out.insert_str(at + "<application".len(), attr);
    }
    if let Some(at) = out.find("<application") {
        let start = out[..at].rfind('\n').map_or(0, |i| i + 1);
        let block: String = permissions.iter().map(|l| format!("{l}\n")).collect();
        out.insert_str(start, &block);
    }
    if let Some(at) = out.rfind("</application>") {
        let start = out[..at].rfind('\n').map_or(0, |i| i + 1);
        let block: String = application.iter().map(|l| format!("{l}\n")).collect();
        out.insert_str(start, &block);
    }
    out
}

fn info_plist(text: &str, entries: &[String]) -> String {
    let mut out = without_marked(text);
    // the last `</dict>` closes the plist's top dictionary
    if !entries.is_empty() && let Some(at) = out.rfind("</dict>") {
        out.insert_str(at, &format!("{}\n", entries.join("\n")));
    }
    out
}

fn xml(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;

    const MANIFEST: &str = "<manifest xmlns:android=\"x\">\n    <application\n        android:label=\"a\">\n    </application>\n</manifest>\n";
    const PLIST: &str = "<plist version=\"1.0\">\n<dict>\n\t<key>A</key>\n\t<string>b</string>\n</dict>\n</plist>\n";

    #[test]
    fn permissions_are_written_once_and_leave_with_config() {
        let p = vec![format!("    <uses-permission android:name=\"android.permission.INTERNET\"/>{MARK}")];
        let once = android_manifest(MANIFEST, &p, &[], true);
        assert!(once.contains("<application android:usesCleartextTraffic=\"true\""), "{once}");
        assert_eq!(once.matches("INTERNET").count(), 1);
        assert_eq!(android_manifest(&once, &p, &[], true), once, "a second build changes nothing");
        assert_eq!(android_manifest(&once, &[], &[], false), MANIFEST, "taken out of config.nuc, gone");

        let e = vec![format!("\t<key>NSCameraUsageDescription</key>{MARK}\n\t<string>{}</string>{MARK}", xml("Scan & go"))];
        let plist = info_plist(PLIST, &e);
        assert!(plist.contains("<string>Scan &amp; go</string>") && plist.ends_with("</dict>\n</plist>\n"), "{plist}");
        assert_eq!(info_plist(&plist, &e), plist);
        assert_eq!(info_plist(&plist, &[]), PLIST);
    }

    #[test]
    fn a_plugins_native_part_is_written_once_and_leaves_with_it() {
        let push = NativePlugin {
            min_sdk: 26,
            compile_sdk: 37,
            desugaring: "a:b:1".into(),
            android_application: "<receiver a=\"b\">\n</receiver>".into(),
            android_strings: vec![("project_id".into(), "firebase.projectId".into()), ("x".into(), "firebase.none".into())],
            android_keep: vec!["-keep class A".into()],
            min_ios: 16,
            ios_background: vec!["remote-notification".into()],
            ios_push: true,
            ios_launch: "start()".into(),
            ..Default::default()
        };
        let on = [&push, &push];

        let app = "android {\n    compileSdk = flutter.compileSdkVersion\n}\n";
        let kts = gradle(app, &on, true);
        assert!(kts.contains("minSdk = Math.max(flutter.minSdkVersion, 26)") && kts.contains("isCoreLibrary"), "{kts}");
        assert!(gradle(app, &on, false).contains("{ coreLibraryDesugaringEnabled = true }"));
        assert_eq!(gradle(&kts, &on, true), kts);
        assert_eq!(gradle(&kts, &[], true), app);

        let inside: Vec<String> = push.android_application.lines().map(|l| format!("        {l}{MARK}")).collect();
        let manifest = android_manifest(MANIFEST, &[], &inside, false);
        assert!(manifest.contains("</receiver>") && manifest.find("</receiver>") < manifest.find("</application>"));
        assert_eq!(android_manifest(&manifest, &[], &[], false), MANIFEST);

        let xml = strings(&on, |p| (p == "firebase.projectId").then(|| "it's <me>".into())).unwrap();
        assert_eq!(xml.matches("<string ").count(), 1, "{xml}");
        assert!(xml.contains("it\\'s &lt;me&gt;"), "{xml}");
        assert_eq!(strings(&on, |_| None), None);
        assert_eq!(keep(&on).unwrap(), "# Generated from config.nuc.\n-keep class A\n");
        assert_eq!(keep(&[]), None);

        let swift = "x {\n    return super.application(application, didFinishLaunchingWithOptions: o)\n}\n";
        let delegate = app_delegate(swift, &[&push]);
        assert!(delegate.contains("    start() // plugins of config.nuc\n    return"), "{delegate}");
        assert_eq!(app_delegate(&delegate, &[]), swift);

        let project = "\t\tINFOPLIST_FILE = Runner/Info.plist;\n\t\tIPHONEOS_DEPLOYMENT_TARGET = 15.0;\n\t\tINFOPLIST_FILE = Tests/Info.plist;\n";
        let signed = xcode(project, true, 16);
        assert_eq!(signed.matches("CODE_SIGN_ENTITLEMENTS").count(), 1);
        assert!(signed.contains("IPHONEOS_DEPLOYMENT_TARGET = 16.0;"));
        assert_eq!(xcode(&signed, true, 16), signed);
        assert_eq!(xcode(&signed, false, 0), project.replace("15.0", "16.0"));
        let own = format!("CODE_SIGN_ENTITLEMENTS = Mine.entitlements;\n{project}");
        assert_eq!(xcode(&own, true, 0), own);
        assert_eq!(background(&on, &[]).unwrap().matches("remote-notification").count(), 1);
        let asked = ["voip", "remote-notification", "audio"].map(String::from);
        let modes = "<array><string>audio</string><string>remote-notification</string><string>voip</string></array>";
        assert!(background(&on, &asked).unwrap().contains(modes));
        assert_eq!(background(&[], &[]), None);
    }

    #[test]
    fn the_identifier_is_written_wherever_the_native_projects_name_it() {
        let kts = "android {\n    namespace = \"com.example.my_app\"\n    defaultConfig {\n        applicationId = \"com.example.my_app\"\n        applicationIdSuffix = \".dev\"\n    }\n}\n";
        let once = gradle_id(kts, "com.shop.app");
        assert_eq!(once, kts.replace("com.example.my_app", "com.shop.app"));
        assert_eq!(gradle_id(&once, "com.shop.app"), once, "a second build changes nothing");
        assert_eq!(gradle_id("  namespace 'a.b'\n", "c.d"), "  namespace 'c.d'\n", "Groovy");

        let ios = "\tPRODUCT_BUNDLE_IDENTIFIER = com.example.myApp.RunnerTests;\n\tPRODUCT_BUNDLE_IDENTIFIER = com.example.myApp;\n\tPRODUCT_BUNDLE_IDENTIFIER = \"com.example.myApp.push-service\";\n\tPRODUCT_BUNDLE_IDENTIFIER = org.other.app;\n";
        let once = bundle_id(ios, "com.shop.app");
        assert_eq!(once, ios.replace("com.example.myApp", "com.shop.app"));
        assert_eq!(bundle_id(&once, "com.shop.app"), once);
        assert_eq!(bundle_id(&once, "com.shop.app.pro"), ios.replace("com.example.myApp", "com.shop.app.pro"));
        let macos = "PRODUCT_BUNDLE_IDENTIFIER = com.example.myApp.RunnerTests;\n";
        assert_eq!(bundle_id(macos, "com.shop.app"), "PRODUCT_BUNDLE_IDENTIFIER = com.shop.app.RunnerTests;\n");
        assert_eq!(bundle_id("PRODUCT_BUNDLE_IDENTIFIER = a.b\n", "c.d"), "PRODUCT_BUNDLE_IDENTIFIER = c.d\n", "xcconfig");
        assert_eq!(bundle_id("no identifier\n", "c.d"), "no identifier\n");
    }

    #[test]
    fn the_title_is_the_name_under_the_icon() {
        let manifest = "<application\n        android:label=\"my_app\"\n        android:name=\"x\">\n    <activity android:label=\"other\"/>\n";
        let named = android_title(manifest, "Tom & \"Co\"");
        assert_eq!(named, manifest.replace("my_app", "Tom &amp; &quot;Co&quot;"));
        assert_eq!(android_title(&named, "my_app"), manifest);
        let plist = "\t<key>CFBundleDisplayName</key>\n\t<string>My App</string>\n\t<key>CFBundleName</key>\n\t<string>my_app</string>\n";
        let named = ios_title(plist, "Tom & Co");
        assert_eq!(named, plist.replace("My App", "Tom &amp; Co"));
        assert_eq!(ios_title(&named, "My App"), plist);
        assert_eq!(ios_title("<dict>\n</dict>\n", "a"), "<dict>\n</dict>\n");
    }

    #[test]
    fn main_activity_follows_the_identifier() {
        let app = std::env::temp_dir().join(format!("nuclear-app-id-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&app);
        let sources = app.join(SOURCES[0]);
        let first = sources.join("com/example/my_app/MainActivity.kt");
        std::fs::create_dir_all(first.parent().unwrap()).unwrap();
        std::fs::write(&first, "package com.example.my_app\n\nclass MainActivity : FlutterActivity()\n").unwrap();
        for (id, package) in [
            ("com.shop.app", "com.shop.app"),
            ("com.shop.app", "com.shop.app"),
            // a folder of the last one, and one above it
            ("com.shop.app.pro", "com.shop.app.pro"),
            ("com.shop", "com.shop"),
            ("in.shop.app", "`in`.shop.app"),
        ] {
            identifier(&app, id).unwrap();
            let now = sources.join(id.replace('.', "/")).join("MainActivity.kt");
            let text = std::fs::read_to_string(&now).unwrap();
            assert_eq!(text, format!("package {package}\n\nclass MainActivity : FlutterActivity()\n"));
            assert_eq!(find_main_activity(&sources), Some(now));
        }
        assert!(!sources.join("com").exists(), "the old packages' folders are gone");
        let _ = std::fs::remove_dir_all(&app);
    }
}
