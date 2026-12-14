# Remote Cursor

Use your phone as the keyboard and mouse of your PC, over your home Wi-Fi.

Version 1 supports a **Windows PC** and an **Android phone**.

## How to use it

1. Install Remote Cursor on the PC with the `.exe` installer. It allows itself through Windows Firewall on private networks.
2. Install the Android app from the `.apk` file.
3. Connect both to the same Wi-Fi. On the phone, tap the PC in the list and type the 6-digit code that the PC shows.

The phone remembers the PC after that, so later it reconnects with one tap. If the PC doesn't show up in the list, tap **Add by address** and type one of the addresses that the PC shows under the code.

### Gestures

| On the trackpad | Does |
| --- | --- |
| Move one finger | Moves the pointer |
| Tap | Left click |
| Tap with two fingers | Right click |
| Tap with three fingers | Middle click |
| Move two fingers | Scrolls |
| Tap, then touch again and move | Drags |

The buttons under the trackpad can also be held down. **Keyboard** opens the phone's own keyboard, and the key bar above it has Esc, Tab, arrows and the modifier keys. Tap a modifier once for the next key, or twice to keep it on. **More keys** opens a full layout with function keys, media keys and common shortcuts.

## Security

- A phone can only control the PC after it enters the code shown on the PC. The code changes after every try, and pairing locks for a while after 5 wrong codes.
- The code is never sent over the network. Pairing uses SPAKE2, and every session is encrypted with Noise (`Noise_NNpsk0_25519_ChaChaPoly_BLAKE2s`) using a key that only the paired phone and the PC know.
- Remove a phone from the PC's **Paired phones** list and it can't connect again.
- The firewall rule only covers private and domain networks. On a public network the PC shows a notice with a link to the network settings.

## Things to know

- **Admin windows:** Windows doesn't let a normal app control windows that run as administrator, such as Task Manager. When one is in front, the phone shows a notice instead of silently doing nothing. Remote Cursor doesn't run as administrator on purpose.
- **Latency:** on one PC, the full send, decrypt and inject pipeline takes about 11 µs at the median and 29 µs at the 99th percentile (5000 round trips over loopback, release build). Over Wi-Fi the network adds a few milliseconds. The phone shows the live round trip at the top of the control screen.

## Building from source

You need Node.js 22, Rust (stable) and, for the Android app, the Android SDK and NDK with Java 17.

```sh
npm ci
npm test                       # frontend tests
cargo test --workspace         # Rust tests
npm run host -- dev            # the PC app, on Windows
npm run phone -- android init  # once, to generate the Android project
npm run phone -- android dev   # the phone app, on a connected phone
```

Build the installers with `npm run host -- build` and `npm run phone -- android build --apk`.

### Layout

| Folder | Holds |
| --- | --- |
| `crates/rc-protocol` | Messages, framing, pairing and session crypto |
| `crates/rc-link` | Encrypted connection over TCP |
| `crates/rc-windows` | Mouse and keyboard input with `SendInput` |
| `crates/rc-store` | Safe file writes for saved settings |
| `host/` | The Windows app (Tauri 2) |
| `phone/` | The Android app (Tauri 2) |
| `shared/` | Theme and helpers used by both apps |

## Releases

Pushing a tag such as `v0.1.0` builds the Windows installer and the Android APK and publishes them as a GitHub Release, with the notes from that version's section in `CHANGELOG.md`. See `.github/workflows/release.yml` for the optional signing secrets.

## License

Apache-2.0. See `LICENSE`.
