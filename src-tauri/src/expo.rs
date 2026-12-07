//! Expo (React Native) apps on phones, without Expo's own build service: Android on this computer (prebuild, then Gradle,
//! signed with the app's upload key that Pubbi makes once and keeps), iPhone on the Network Mac (prebuild, then xcodebuild
//! with automatic signing through the project's App Store Connect key). Each build gets a new build number, since the
//! stores refuse one they have seen. The native folders prebuild writes (android/, ios/) are generated: Expo projects
//! ignore them in git.
use crate::store;
use std::path::{Path, PathBuf};

pub fn is_expo(dir: &str) -> bool {
    let d = Path::new(dir);
    let j = |f: &str| std::fs::read_to_string(d.join(f)).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(t.trim_start_matches('\u{feff}')).ok());
    j("app.json").is_some_and(|v| v.get("expo").is_some())
        || ["app.config.ts", "app.config.js"].iter().any(|f| d.join(f).is_file()) && j("package.json").is_some_and(|v| v["dependencies"]["expo"].is_string())
}

/// Any React Native app (Expo or bare): its iPhone build runs on the Network Mac like an Expo one, without the prebuild
/// when it isn't Expo (it keeps its own ios/ folder).
pub fn is_rn(dir: &str) -> bool {
    let pkg = std::fs::read_to_string(Path::new(dir).join("package.json")).ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(t.trim_start_matches('\u{feff}')).ok());
    is_expo(dir) || pkg.is_some_and(|v| v["dependencies"]["react-native"].is_string())
}

/// Runs around `expo prebuild` in the app's folder. `before` keeps package.json (prebuild rewrites its scripts, and the
/// project isn't ours to change); `after` puts it back, then gives the build a new number: minutes since 2020, so every
/// build is higher than the one before (stores refuse a number they have seen; Play's limit is 2.1 billion).
const HELPER_JS: &str = r#"// Pubbi's helper around expo prebuild (src-tauri/src/expo.rs)
const fs = require('fs'), os = require('os'), path = require('path'), crypto = require('crypto');
const keep = path.join(os.tmpdir(), 'pubbi-package-' + crypto.createHash('sha1').update(process.cwd()).digest('hex').slice(0, 12) + '.json');
const back = () => { if (fs.existsSync(keep)) { const t = fs.readFileSync(keep, 'utf8'); if (fs.readFileSync('package.json', 'utf8') !== t) fs.writeFileSync('package.json', t); fs.unlinkSync(keep); } };
if (process.argv[2] === 'before') { back(); fs.copyFileSync('package.json', keep); }
else {
  back();
  const n = Math.floor((Date.now() - Date.UTC(2020, 0, 1)) / 60000), f = 'android/app/build.gradle';
  fs.writeFileSync(f, fs.readFileSync(f, 'utf8').replace(/versionCode\s+\d+/, 'versionCode ' + n));
  console.log('build number ' + n);
  const cm = process.env.PUBBI_CMAKE_DIR, lp = 'android/local.properties';
  if (cm) { const t = fs.existsSync(lp) ? fs.readFileSync(lp, 'utf8').replace(/^cmake\.dir=.*\n?/m, '') : ''; fs.writeFileSync(lp, t + (t && !t.endsWith('\n') ? '\n' : '') + 'cmake.dir=' + cm.replace(/\\/g, '/') + '\n'); }
}
"#;

/// Windows: React Native's C++ parts (reanimated, gesture handler) nest their build paths past Windows' 260-character
/// limit when the project sits in a deep folder, and ninja then can't make its folders. A mapped drive letter (subst)
/// doesn't help: Gradle sees both the mapped and the real path and refuses. So the build runs in a mirror of the project
/// in a short folder on the same drive (<drive>:\pb\<name>, without node_modules, git and the generated native folders,
/// which stay there between builds so the next one is quicker), and the bundle comes back to the project's own
/// android/app/build/outputs, where the store upload looks.
/// ponytail: the mirror keeps its own node_modules (disk); same-named projects share one mirror (only slower).
const ANDROID_CMD: &str = r#"@echo off
rem Pubbi (src-tauri/src/expo.rs): builds an Expo app's Android bundle in a short folder. Usage: expo-android.cmd <project folder> <helper.js>
setlocal
set "SRC=%~f1"
set "W=%~d1\pb\%~nx1"
echo Building in %W% (short paths for Windows)
robocopy "%SRC%" "%W%" /MIR /XD node_modules .git android ios .expo /NFL /NDL /NJH /NJS /NP >nul
if errorlevel 8 (echo Couldn't copy the project to %W%. & exit /b 1)
rem the SDK's default CMake (3.22) brings a ninja that can't use long paths even with Windows' long paths on; 3.31's can
if defined PUBBI_SDK if not exist "%PUBBI_SDK%\cmake\3.31.6\bin\ninja.exe" (
  echo Installing CMake 3.31.6 into the Android SDK, once
  echo y| call "%PUBBI_SDK%\cmdline-tools\latest\bin\sdkmanager.bat" --install "cmake;3.31.6" >nul
)
if defined PUBBI_SDK if exist "%PUBBI_SDK%\cmake\3.31.6\bin\ninja.exe" set "PUBBI_CMAKE_DIR=%PUBBI_SDK%\cmake\3.31.6"
pushd "%W%"
call npm install --no-audit --no-fund && node "%~2" before && call npx expo prebuild --platform android --no-install && node "%~2" after && cd android && call .\gradlew.bat --no-daemon -Pkotlin.compiler.execution.strategy=in-process bundleRelease
set "E=%errorlevel%"
popd
if not "%E%"=="0" exit /b %E%
set "O=android\app\build\outputs\bundle\release"
if not exist "%SRC%\%O%" mkdir "%SRC%\%O%"
copy /y "%W%\%O%\app-release.aab" "%SRC%\%O%\" >nul || (echo Couldn't copy the bundle back. & exit /b 1)
echo Bundle: %SRC%\%O%\app-release.aab
"#;

/// The Android build: (command, environment). The environment signs the bundle with the upload key (Gradle's injected
/// signing, the same Android Studio uses), so nothing in the project changes.
pub fn android(dir: &str) -> Result<(String, Vec<(String, String)>), String> {
    let pkg = package(dir).ok_or("no android.package in app.json: add one (like com.example.app) and build again")?;
    let (key, pw) = upload_key(&pkg)?;
    let h = store::home().join("expo-prebuild.js");
    if std::fs::read_to_string(&h).ok().as_deref() != Some(HELPER_JS) { std::fs::write(&h, HELPER_JS).map_err(|e| e.to_string())?; }
    // --no-daemon and Kotlin in-process: Gradle's and Kotlin's daemons would stay running for hours after the build
    let cmd = if cfg!(windows) {
        let c = store::home().join("expo-android.cmd");
        let t = ANDROID_CMD.replace("\r\n", "\n").replace('\n', "\r\n"); // cmd wants CRLF, whatever the checkout has
        if std::fs::read_to_string(&c).ok().as_deref() != Some(t.as_str()) { std::fs::write(&c, t).map_err(|e| e.to_string())?; }
        format!("\"{}\" \"{dir}\" \"{}\"", c.display(), h.display())
    } else {
        let h = h.display();
        format!("node \"{h}\" before && npx expo prebuild --platform android --no-install && node \"{h}\" after && cd android && ./gradlew --no-daemon -Pkotlin.compiler.execution.strategy=in-process bundleRelease")
    };
    let p = "ORG_GRADLE_PROJECT_android.injected.signing.";
    let mut env = vec![(format!("{p}store.file"), key.display().to_string()), (format!("{p}store.password"), pw.clone()),
        (format!("{p}key.alias"), "upload".into()), (format!("{p}key.password"), pw)];
    let sdk = ["ANDROID_HOME", "ANDROID_SDK_ROOT"].iter().filter_map(std::env::var_os).map(PathBuf::from)
        .chain(dirs::data_local_dir().map(|d| d.join("Android").join("Sdk"))).find(|d| d.join("cmdline-tools").is_dir() || d.join("cmake").is_dir());
    if let Some(s) = sdk { env.push(("PUBBI_SDK".into(), s.display().to_string())); }
    Ok((cmd, env))
}

fn package(dir: &str) -> Option<String> {
    let t = std::fs::read_to_string(Path::new(dir).join("app.json")).ok()?;
    serde_json::from_str::<serde_json::Value>(t.trim_start_matches('\u{feff}')).ok()?["expo"]["android"]["package"].as_str().map(String::from)
}

/// The app's upload key: ~/.clauracle/keys/<package>-upload.jks, its password in the OS keychain. Made the first time;
/// Google Play keeps the real signing key (Play App Signing) and only checks uploads against this one.
pub fn upload_key(pkg: &str) -> Result<(PathBuf, String), String> {
    if !pkg.chars().all(|c| c.is_ascii_alphanumeric() || "._".contains(c)) { return Err(format!("{pkg} isn't a package name")); }
    let f = store::home().join("keys").join(format!("{pkg}-upload.jks"));
    let slot = format!("android-upload:{pkg}");
    if f.is_file() {
        return store::get_token(&slot).map(|pw| (f.clone(), pw))
            .ok_or(format!("the upload key {} has lost its password: move the file away and build again for a new one (Play Console › App signing can take a new upload key)", f.display()));
    }
    let mut b = [0u8; 18];
    getrandom::getrandom(&mut b).map_err(|e| e.to_string())?;
    let pw: String = b.iter().map(|x| format!("{x:02x}")).collect();
    std::fs::create_dir_all(f.parent().unwrap()).map_err(|e| e.to_string())?;
    let kt = std::env::var_os("JAVA_HOME").map(|h| PathBuf::from(h).join("bin").join(if cfg!(windows) { "keytool.exe" } else { "keytool" }))
        .filter(|k| k.is_file()).map(|k| k.display().to_string()).unwrap_or_else(|| "keytool".into());
    let mut c = std::process::Command::new(&kt);
    c.args(["-genkeypair", "-storetype", "PKCS12", "-keystore"]).arg(&f).args(["-alias", "upload", "-keyalg", "RSA", "-keysize", "2048",
        "-validity", "10000", "-storepass", &pw, "-keypass", &pw, "-dname", &format!("CN={pkg}")]);
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); }
    let o = c.output().map_err(|e| format!("couldn't start keytool (it comes with the Java JDK, Settings › Build & Release): {e}"))?;
    if !o.status.success() || !f.is_file() { return Err(format!("couldn't make the upload key: {}", String::from_utf8_lossy(&o.stderr).lines().last().unwrap_or("keytool failed"))); }
    store::set_token(&slot, &pw);
    if store::get_token(&slot).as_deref() != Some(pw.as_str()) { let _ = std::fs::remove_file(&f); return Err("couldn't keep the upload key's password in the keychain".into()); }
    Ok((f, pw))
}

/// The iPhone build, run on the Network Mac after its `npm install`: checks the disk, installs CocoaPods when missing,
/// prebuilds, then archives and exports an App Store .ipa into build/pubbi-ios/ (pulled back by mac_pull). Signing is
/// automatic with the App Store Connect key (ASC_*), in a keychain of its own that stays unlocked for the build
/// (over ssh the login keychain is locked, and codesign then fails).
pub const IOS: &str = r#"export DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer
[ -d "$DEVELOPER_DIR" ] || { echo "Xcode isn't in /Applications on the Mac: install it from the App Store, open it once, then build again."; exit 1; }
free=$(df -k . | awk 'NR==2 {print $4}')
if [ "$free" -lt 12000000 ]; then echo "Only $((free / 1048576)) GB free on the Mac: an iPhone build needs about 12 GB. Free some space there and build again."; exit 1; fi
for k in ASC_KEY_ID ASC_ISSUER_ID ASC_PRIVATE_KEY APPLE_TEAM_ID; do [ -n "${(P)k}" ] || { echo "$k isn't in the project's .env yet: connect the Apple account (the AI puts its connect step in the chat: show connect apple)."; exit 1; }; done
command -v pod >/dev/null || { echo "Installing CocoaPods (once)"; brew install cocoapods </dev/null; }
# </dev/null on each: this script arrives on stdin (ssh), and a command that reads stdin would eat the rest of it
if grep -q '"expo"' package.json 2>/dev/null && { [ -f app.json ] && grep -q '"expo"' app.json || [ -f app.config.ts ] || [ -f app.config.js ]; }; then
  npx expo prebuild --platform ios </dev/null
else # bare React Native: its own ios/ folder, pods installed here
  [ -d ios ] || { echo "This React Native app has no iPhone project (an ios/ folder) yet: ask the AI to add it (React Native's template for this version), then build again."; exit 1; }
  (cd ios && pod install </dev/null) || { echo "pod install failed: see above."; exit 1; }
fi
ws=$(ls -d ios/*.xcworkspace | head -1); s=$(basename "$ws" .xcworkspace)
n=$(( ($(date +%s) - 1577836800) / 60 ))
/usr/libexec/PlistBuddy -c "Set :CFBundleVersion $n" "ios/$s/Info.plist" && echo "build number $n"
kc="$HOME/Library/Keychains/pubbi-build.keychain-db"; [ -f "$kc" ] || security create-keychain -p "$PUBBI_KC" "$kc"
security unlock-keychain -p "$PUBBI_KC" "$kc"; security set-keychain-settings -lut 7200 "$kc"
was=$(security default-keychain -d user | tr -d ' "'); security list-keychains -d user -s "$kc" login.keychain-db; security default-keychain -d user -s "$kc"
p8=$(mktemp -d)/AuthKey.p8; printf '%s\n' "$ASC_PRIVATE_KEY" > "$p8"
trap 'rm -rf "$(dirname "$p8")"; security default-keychain -d user -s "$was"' EXIT
auth=(-allowProvisioningUpdates -authenticationKeyPath "$p8" -authenticationKeyID "$ASC_KEY_ID" -authenticationKeyIssuerID "$ASC_ISSUER_ID")
rm -rf build/pubbi-ios && mkdir -p build/pubbi-ios
# archived unsigned: Xcode would sign it with a development profile, which needs a registered iPhone; the export signs for the App Store
xcodebuild -workspace "$ws" -scheme "$s" -configuration Release -destination generic/platform=iOS -archivePath build/pubbi-ios/app.xcarchive archive DEVELOPMENT_TEAM="$APPLE_TEAM_ID" CODE_SIGNING_ALLOWED=NO "${auth[@]}" </dev/null | grep -E "error|warning: .*sign|ARCHIVE|BUILD" || true
[ -d build/pubbi-ios/app.xcarchive ] || { echo "The archive failed: see the errors above."; exit 1; }
cat > build/pubbi-ios/export.plist <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict><key>method</key><string>app-store-connect</string><key>signingStyle</key><string>automatic</string><key>teamID</key><string>$APPLE_TEAM_ID</string><key>destination</key><string>export</string></dict></plist>
EOF
xcodebuild -exportArchive -archivePath build/pubbi-ios/app.xcarchive -exportOptionsPlist build/pubbi-ios/export.plist -exportPath build/pubbi-ios "${auth[@]}" </dev/null
ls build/pubbi-ios/*.ipa"#;

/// The password of the Mac's build keychain, made once and kept in this computer's keychain.
pub fn mac_keychain_pw() -> String {
    if let Some(p) = store::get_token("mac-build-keychain") { return p; }
    let mut b = [0u8; 18];
    let _ = getrandom::getrandom(&mut b);
    let p: String = b.iter().map(|x| format!("{x:02x}")).collect();
    store::set_token("mac-build-keychain", &p);
    p
}

#[cfg(test)]
mod tests {
    #[test]
    fn finds_expo_and_package() {
        let d = std::env::temp_dir().join("pubbi-expo-test");
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let s = d.to_string_lossy().to_string();
        assert!(!super::is_expo(&s));
        std::fs::write(d.join("app.json"), r#"{"expo": {"android": {"package": "no.example.app"}}}"#).unwrap();
        assert!(super::is_expo(&s));
        assert_eq!(super::package(&s).as_deref(), Some("no.example.app"));
        assert!(super::upload_key("bad;name").is_err());
        std::fs::remove_dir_all(&d).unwrap();
    }
}

/// Builds the Android bundle of the Expo app in PUBBI_EXPO_DIR with the same command and signing as a real build.
/// `PUBBI_EXPO_DIR=<folder> cargo test --manifest-path src-tauri/Cargo.toml expo_android_live -- --ignored --nocapture`
#[cfg(test)]
#[test]
#[ignore]
fn expo_android_live() {
    let Some(dir) = std::env::var_os("PUBBI_EXPO_DIR").map(|d| d.to_string_lossy().into_owned()) else { return };
    let (cmd, env) = android(&dir).unwrap();
    println!("CMD {cmd}");
    #[cfg(windows)]
    let mut c = { use std::os::windows::process::CommandExt; let mut c = std::process::Command::new("cmd"); c.raw_arg(format!("/S /C \"{cmd}\"")); c };
    #[cfg(not(windows))]
    let mut c = { let mut c = std::process::Command::new("sh"); c.args(["-c", &cmd]); c };
    let ok = c.current_dir(&dir).envs(env).status().unwrap().success();
    println!("BUILD {}", if ok { "ok" } else { "failed" });
    let aab = Path::new(&dir).join("android/app/build/outputs/bundle/release/app-release.aab");
    println!("AAB {} {}", aab.is_file(), aab.metadata().map(|m| m.len()).unwrap_or(0));
}

/// Builds the iPhone .ipa of the Pubbi project whose folder is PUBBI_EXPO_DIR on the Network Mac, with the same sync, script,
/// keys and pull as a real build (steps.rs mac_ios), without the app.
/// `PUBBI_EXPO_DIR=<folder> cargo test --manifest-path src-tauri/Cargo.toml expo_ios_live -- --ignored --nocapture`
#[cfg(test)]
#[test]
#[ignore]
fn expo_ios_live() {
    let Some(dir) = std::env::var_os("PUBBI_EXPO_DIR").map(|d| d.to_string_lossy().into_owned()) else { return };
    let cfg = store::load();
    let norm = |s: &str| s.replace('\\', "/").trim_end_matches('/').to_lowercase();
    let p = cfg.projects.iter().find(|p| norm(&p.path) == norm(&dir)).expect("no Pubbi project with that folder");
    let mut keys: Vec<(String, String)> = store::env_parse(&store::env_text(&Path::new(&dir).join(".env")).unwrap_or_default()).into_iter()
        .filter(|(k, _)| k.starts_with("ASC_") || k.starts_with("EXPO_PUBLIC_") || k == "APPLE_TEAM_ID").collect();
    keys.push(("PUBBI_KC".into(), mac_keychain_pw()));
    store::mac_sync(&cfg.mac, &p.id, &dir).unwrap();
    let host = if cfg.mac.user.trim().is_empty() { cfg.mac.host.trim().to_string() } else { format!("{}@{}", cfg.mac.user.trim(), cfg.mac.host.trim()) };
    let mut c = std::process::Command::new("ssh");
    c.args(["-o", "BatchMode=yes", &host, "zsh -l -s"]).stdin(std::process::Stdio::piped());
    let mut ch = c.spawn().unwrap();
    use std::io::Write;
    ch.stdin.take().unwrap().write_all(store::mac_script(&cfg.mac, &p.id, &IOS.replace('\r', ""), &keys).as_bytes()).unwrap();
    let ok = ch.wait().unwrap().success();
    println!("BUILD {}", if ok { "ok" } else { "failed" });
    if ok { store::mac_pull(&cfg.mac, &p.id, &dir).unwrap(); }
    let ipa = std::fs::read_dir(Path::new(&dir).join("build/pubbi-ios")).into_iter().flatten().flatten().find(|e| e.path().extension().is_some_and(|x| x == "ipa"));
    println!("IPA {}", ipa.map(|e| format!("{} {}", e.file_name().to_string_lossy(), e.metadata().map(|m| m.len()).unwrap_or(0))).unwrap_or("none".into()));
}
