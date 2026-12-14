# Changelog

## 0.1.1

- Fixed: the Android app closed when you scanned the QR code. The scanner now runs inside the app, and camera problems show a message instead.
- Updates: both apps check the Releases page for a new version. The PC app downloads and runs the installer after Windows asks. The phone downloads the new APK and opens Android's installer for you to confirm. Every download is checked against the release's checksums first.
- Settings on the phone: lock the screen sideways or upright, or let it turn, and turn multi-touch gestures off so only one finger counts.
- The left and right click buttons show mouse icons.
- The phone layout fits upright and sideways screens better: bigger click buttons, a keyboard that sizes to the screen, and two columns of settings when sideways.
- The Windows installer uses the Remote Cursor icon and shows it on the welcome page.
- If you installed 0.1.0 on Android, remove it once before installing 0.1.1. Version 0.1.0 was signed with a temporary key, so Android won't install over it.

## 0.1.0

First version, for a Windows PC and an Android phone.

- Use the phone as a trackpad with tap to click, two-finger scroll, right and middle click, and drag.
- Turn the phone sideways for a full keyboard with function keys, navigation keys, a number pad and a scroll strip. The navigation keys and number pad can be hidden for bigger keys.
- Type with the phone's own keyboard, plus a key bar and a full layout with function keys, media keys and shortcuts.
- Find the PC on the same Wi-Fi without typing an address, or add it by address.
- Pair by scanning the QR code on the PC, or by typing its 6-digit code. Sessions are encrypted, and paired phones can be removed from the PC.
- See when an administrator window can't be controlled.
- The Windows installer adds a firewall rule for private networks.
