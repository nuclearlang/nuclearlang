//! `permissions(...)` of a mobile project's config.nuc, written in the native projects of the app at every build:
//! the Android manifest's `<uses-permission>` and the iOS Info.plist's reasons. What the build wrote carries a
//! marker, so a permission taken out of config.nuc leaves the app at the next build.

use nuclear_dialect::Dialect;
use nuclear_transpile::project;
use std::path::Path;

const SECTION: &str = "permissions";
const MARK: &str = "<!-- permissions of config.nuc -->";
const ANDROID: &str = "android/app/src/main/AndroidManifest.xml";
const IOS: &str = "ios/Runner/Info.plist";

/// Writes the project's permissions (and always the network's: every app has its connection manager) in the app.
pub fn write(root: &Path, app: &Path, d: &Dialect) -> Result<(), String> {
    let Some(known) = d.project.manifest.as_ref().map(|m| &m.permissions).filter(|p| !p.is_empty()) else {
        return Ok(());
    };
    let values = project::manifest_options(root, d).remove(SECTION).unwrap_or_default();
    let mut asked: Vec<(String, String)> = vec![("internet".into(), String::new())];
    let mut cleartext = false;
    for (name, value, _) in values {
        if name == "cleartext" {
            cleartext = value == "true";
        } else {
            asked.push((name, value));
        }
    }
    let android: Vec<String> = asked
        .iter()
        .flat_map(|(n, _)| known.get(n).map(|p| p.android.clone()).unwrap_or_default())
        .map(|name| format!("    <uses-permission android:name=\"{name}\"/>{MARK}"))
        .collect();
    let ios: Vec<String> = asked
        .iter()
        .filter_map(|(n, why)| Some((known.get(n).map(|p| p.ios.as_str()).filter(|k| !k.is_empty())?, why)))
        .map(|(key, why)| format!("\t<key>{key}</key>{MARK}\n\t<string>{}</string>{MARK}", xml(why)))
        .chain(cleartext.then(|| {
            format!("\t<key>NSAppTransportSecurity</key>{MARK}\n\t<dict><key>NSAllowsArbitraryLoads</key><true/></dict>{MARK}")
        }))
        .collect();
    edit(&app.join(ANDROID), |text| android_manifest(text, &android, cleartext))?;
    edit(&app.join(IOS), |text| info_plist(text, &ios))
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
    let lines: Vec<&str> = text.lines().filter(|l| !l.ends_with(MARK)).collect();
    lines.join("\n") + if text.ends_with('\n') { "\n" } else { "" }
}

fn android_manifest(text: &str, permissions: &[String], cleartext: bool) -> String {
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
        let once = android_manifest(MANIFEST, &p, true);
        assert!(once.contains("<application android:usesCleartextTraffic=\"true\""), "{once}");
        assert_eq!(once.matches("INTERNET").count(), 1);
        assert_eq!(android_manifest(&once, &p, true), once, "a second build changes nothing");
        assert_eq!(android_manifest(&once, &[], false), MANIFEST, "taken out of config.nuc, gone");

        let e = vec![format!("\t<key>NSCameraUsageDescription</key>{MARK}\n\t<string>{}</string>{MARK}", xml("Scan & go"))];
        let plist = info_plist(PLIST, &e);
        assert!(plist.contains("<string>Scan &amp; go</string>") && plist.ends_with("</dict>\n</plist>\n"), "{plist}");
        assert_eq!(info_plist(&plist, &e), plist);
        assert_eq!(info_plist(&plist, &[]), PLIST);
    }
}
