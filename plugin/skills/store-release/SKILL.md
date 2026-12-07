---
name: store-release
description: Use when the user wants their phone app (Expo / React Native, Tauri, Flutter, Capacitor) on the App Store or Google Play for the first time, or asks how to release it to iPhone or Android. Walks them through each store's setup in the Browser tab, pointing at every click, and does the builds and uploads itself.
---

# Phone app to the stores

Pubbi does the builds and uploads; the user does the clicks only a person may do (accepting agreements, paying, creating
the app record, the first Play upload). Work in the project's browser (the user sees it as the preview in the chat) with the `browser` tool: `open` the page, `read`
it, then `point` at the next control with one short line of what to do. Never type the user's details: forms with them go
through `fill`. Keys go through `take` (you never see them), a store's connect step in the chat (`show connect` with service apple or play),
or `env` ask for a single value. Never send the user to Settings or a panel: everything happens in the chat.

One store at a time, one step per message. Say where they are ("Step 3 of 7: the app record"), what it is for in one plain
sentence, and wait for the page to change before the next step. If a site refuses Pubbi's browser (Google sign-in sometimes
does), say so and give the same step as a short numbered list for their own browser.

## Before either store

1. The app's ids: Expo keeps them in `app.json` (`expo.ios.bundleIdentifier`, `expo.android.package`), like `no.company.app`.
   If one is missing, propose one from the website's domain reversed and ask before writing it: it can never change after the
   first upload.
2. The backend: if the app uses Supabase, check the hosted project has every migration (`supabase/migrations`) applied
   (the `service` tool for Supabase: list the applied migrations, apply the missing ones with the user's yes) and that the app's
   public keys (`EXPO_PUBLIC_SUPABASE_URL`, `EXPO_PUBLIC_SUPABASE_PUBLISHABLE_KEY`) are in `.env` (`env` list; missing ones: `env` set, or `env` ask), since the phone build bakes them in.
3. Privacy policy and support page online (the project's Website service): both stores ask for the links.

## Google Play

1. **Developer account.** `show connect` with service play puts the connect step in the chat. New accounts pay a one-time fee and verify identity: the user's
   steps, point at them. Personal accounts must run a closed test with testers before going public: tell them early.
2. **Create the app** at https://play.google.com/console › Create app: name, language, app or game, free or paid, the
   declarations (theirs to tick).
3. **Build.** Release panel, Android target. For Expo, Pubbi runs prebuild and Gradle, signs with the app's upload key (made
   once, kept in `~/.clauracle/keys/`, password in the keychain) and gives each build a new number. Output:
   `android/app/build/outputs/bundle/release/app-release.aab`.
4. **First upload by hand** (Google allows the API only after one): Test and release › Testing › Internal testing › Create
   new release, accept Play App Signing, upload the .aab from step 3. Point at each button, name the file's path.
5. **Service account** so later uploads are Pubbi's: the Google Play connect step in the chat (`show connect` play)
   makes it with gcloud in one press and saves its key; then Play
   Console › Users and permissions › Invite new users, paste its email, give it release rights.
6. **Store listing and App content** (content rating, target audience, data safety, privacy policy link): point through
   them; answer data safety from what the code actually collects (read it, list it for the user to confirm).
7. From then on: the release panel's **Stores** row, Google Play › **Send**, uploads the newest .aab and the texts in `store/play/`.

## App Store (iPhone)

1. **Developer account** (paid yearly) and **App Store Connect API key**: `show connect` with service apple (the guided
   setup in the chat makes the signing request and picks the .p8 from Downloads). The key needs the
   **Admin** role: automatic signing uses it to make the certificate and profile. Pubbi saves `ASC_KEY_ID`, `ASC_ISSUER_ID`,
   `ASC_PRIVATE_KEY` and `APPLE_TEAM_ID`.
2. **A Mac.** iPhone builds need Xcode. On Windows or Linux: Pubbi's **Network Mac** (the same Mac connection the app's other Mac builds use; a Mac in the same
   network, ssh on, Xcode installed and opened once, about 12 GB free). Pubbi copies the project there, installs CocoaPods
   if missing, builds and brings the .ipa back.
3. **App record** at https://appstoreconnect.apple.com/apps › + › New App: platform iOS, name, language, the bundle id (it
   shows once the first build registered it, or register it under Identifiers), SKU (any short text). The user's click.
4. **Build.** Release panel, iOS target. Signing is automatic; no certificates to make by hand. Output: `build/pubbi-ios/*.ipa`.
5. **Upload.** The **Stores** row, App Store › **Send**, uploads the .ipa and the texts and screenshots in `store/appstore/`.
   Apple processes it for 10 to 30 minutes; then it appears under TestFlight.
6. **TestFlight, then review.** Internal testers need no review. For the store: the version page (screenshots, description,
   privacy answers in App Privacy, the sign-in for the reviewer if the app has accounts), then Add for Review. Submitting is
   the user's click.

## Things that go wrong

- Play "package name already used": someone owns that id; pick another before the first upload.
- Play "version code already used": build again (each build gets a new number).
- iPhone "No Account for Team" or "No profiles": the API key isn't Admin, or the agreements in App Store Connect › Business
  are waiting for the user to accept them.
- The Mac is out of space: Pubbi stops before building and says how much is free; Xcode's DerivedData and old simulators
  (Xcode › Settings › Platforms) free the most.
