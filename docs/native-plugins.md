# Native plugins

[`g3-native-plugins`](https://github.com/g3techhq/g3-native-plugins) is how a
Dioxus app reaches what a WebView cannot: the share sheet, the keychain, Sign in
with Apple, system Back. One call site serves web, Android, and iOS.

---

## Enabling a plugin

Each plugin is a Cargo feature. The template enables four:

```toml
g3-native-plugins = { version = "0.7", features = ["back-button", "clipboard", "external-url", "safe-area"] }
```

| Feature | Android | iOS | Web | What it does |
| --- | --- | --- | --- | --- |
| `back-button` | yes | yes | — | System Back and the iOS edge swipe. Wired to navigation already; see [navigation.md](navigation.md) |
| `clipboard` | yes | yes | yes | Copy, and the native share sheet (Web Share in a browser) |
| `external-url` | yes | yes | yes | Open a URL in the system browser |
| `safe-area` | yes | — | — | Keeps the header and tab bar clear of Android's status and gesture bars, which older WebViews leave at 0 for `env(safe-area-inset-*)`. Started by `ThemedShell` in `src/app.rs`; also hides the bars (`set_bars_hidden`). iOS and browsers report `env()` correctly |
| `storage` | yes | yes | yes\* | Key-value storage in the Keystore / Keychain. \*`localStorage` on web, **unencrypted** |
| `auth` | yes | yes | — | Google Sign-In (Android), Sign in with Apple (iOS) |
| `deep-links` | yes | yes | — | Receive the URL a universal link or App Link opened the app with |
| `geolocation` | yes | yes | yes | Position requests and the permission prompt |
| `camera-microphone` | yes | yes | yes | Permission state and prompts around `getUserMedia` |
| `media` | yes | yes | yes | Background playback, lock-screen controls, picture-in-picture |
| `in-app-purchases` | yes | yes | — | StoreKit 2 and Play Billing: products, purchases, subscriptions, restore |
| `notifications` | yes | yes | yes | Local notifications, shown now or scheduled, with buttons, replies and Android channels |
| `push-notifications` | yes | yes | yes | APNs, Firebase Cloud Messaging and Web Push: tokens, messages and taps. Needs a Firebase project on Android |
| `updater` | yes | yes | — | Updates the installed app from signed releases: an APK (with `updater-install`), desktop installers, iOS ad hoc builds. The template's `sideload` feature wires it up; see [deployment.md](deployment.md#in-app-updates) |

"—" means the calls compile and do nothing. **A plugin never fails the build on
a platform it does not support**, which is what lets one dependency line serve
every target — and also means an unsupported platform shows up as nothing
happening, not as an error. Check this table first.

The crate README has the details for each: required `Dioxus.toml` permissions,
provisioning, the platform differences each one surfaces, and a desktop
column.

---

## Calling one

Each plugin is a handle: a `Copy` value made where it is used, with `&self`
methods. Every handle of a plugin reaches the same process-wide native object,
so there is nothing to install and no context to read. A call that waits for
the platform is an `async fn`; move the handle into a task and await it there:

```rust
use g3_native_plugins::Clipboard;

let clipboard = Clipboard::new();
spawn(async move {
    let _ = clipboard.copy_to_clipboard("Hello".to_string()).await;
});
```

### No `cfg`, and why the markup must not have one

Every handle and every call exists on every target, the **server** build
included: it is an ordinary host binary that renders every component to HTML,
and the handles compile there like anywhere else. So a component calls a
plugin with no `cfg` at all:

```rust
#[component]
fn ShareButton() -> Element {
    rsx! {
        Button {
            onclick: move |_| {
                let clipboard = Clipboard::new();
                spawn(async move {
                    let _ = clipboard.share("Built on the g3 stack".to_string()).await;
                });
            },
            "Share"
        }
    }
}
```

Never wrap the `rsx!` itself in `cfg`. The server renders HTML that the WASM
client then hydrates, and a tree that differs between the two breaks hydration
in a way that surfaces as unrelated event handlers silently doing nothing. To
hide what a platform lacks, ask the handle's `is_supported()` in a handler or
effect, not the target in the markup.

`Legal` in `src/components/settings.rs` (`ExternalUrl`) and `use_copy_link` in
`src/components/shared/copy_link.rs` (`Clipboard`) are working examples.

### Results arrive by awaiting

Plugins whose answer comes back later — sign-in, location, purchases — are
`async fn`s that return it: the native side notifies Rust when the answer is
stored, and the waiting task wakes. Nothing polls. (For Google and Apple
sign-in you do not write this: `g3_auth::google::GoogleSignIn` and
`g3_auth::apple::AppleSignIn` do it and post the credential to the server;
see [authentication.md](authentication.md).)

```rust
let challenge = prepare_apple_signin(true, None).await?;
let auth = g3_native_plugins::Auth::new();
// `Ok(None)` is a cancel.
if let Some(credential) = auth
    .sign_in_with_apple(&challenge.state, &challenge.nonce)
    .await?
{
    // Consume the stored challenge, compare state, verify the hashed
    // nonce in the ID token, and exchange authorization_code.
}
```

What arrives on its own — deep links, notification taps, pushes, purchases
completed elsewhere — is a stream, `async fn next_…()`, read from one loop:

```rust
use_future(move || async move {
    let deep_links = g3_native_plugins::DeepLinks::new();
    while let Ok(url) = deep_links.next_link().await {
        // Navigate.
    }
});
```

Where the plugin has nothing (a browser, for deep links) a request fails at
once and a stream never yields, so the loop waits instead of spinning. The updater
reports its state the same way: loop on `Updater::state_changed(&seen)`.

---

## Adding one

1. Add the feature to `g3-native-plugins` in `Cargo.toml`.
2. Declare any permission it needs in `Dioxus.toml` (`[permissions]`,
   `[ios]`, `[android]`) — the crate README says which. A missing declaration
   usually fails silently on Android and terminates the app on iOS.
3. Make its handle where it is used and call it, as above.
4. Check `just check`, which builds every feature set, the server's included.
5. Test on a device or emulator. The web build tells you nothing about the
   native implementation.
