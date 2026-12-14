<p align="center">
  <img src="assets/brand/icon.png" alt="Remote Cursor icon" width="128" height="128" />
</p>

<h1 align="center">Remote Cursor</h1>

<p align="center">
  <a href="https://github.com/cresmarmat-an/remote-cursor/actions/workflows/ci.yml"><img src="https://github.com/cresmarmat-an/remote-cursor/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI status" /></a>
  <a href="https://github.com/cresmarmat-an/remote-cursor/actions/workflows/release.yml"><img src="https://github.com/cresmarmat-an/remote-cursor/actions/workflows/release.yml/badge.svg" alt="Release status" /></a>
</p>

<p align="center">Use your phone as the keyboard and mouse of your PC over Wi-Fi. Scan the QR code on the PC once, and the phone reconnects on its own after that.</p>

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

## License

Apache-2.0. See `LICENSE`.
