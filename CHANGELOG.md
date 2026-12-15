# Changelog

## 0.1.2

- Update both apps. The phone and the PC now talk in a newer way, so 0.1.2 doesn't connect to 0.1.1 or older.
- The phone layout fits the screen upright and sideways. The app keeps clear of the status bar, navigation bar, camera cutout and the phone's own keyboard.
- Choose what the control screen shows: keyboard and mouse, keyboard only, or mouse only. Change it in Settings or with the button at the top of the control screen. The choice is remembered.
- The on-screen keyboard works like a real one. Keys go down when touched and up when let go, so holding a key repeats it at the PC's own repeat speed, and Alt held with Tab walks through windows.
- Left and right Shift, Ctrl, Alt and Win are separate keys. Hold a modifier while pressing other keys, or tap it to use it once, tap twice to lock it, and tap again to let go. Tap Win twice to open Start.
- Held modifiers also apply to clicks and scrolling, such as Ctrl and scroll to zoom.
- Caps Lock, Num Lock and Scroll Lock have lights that show the PC's real state.
- Every held key and button is let go when the connection drops, when you switch what the screen shows, and when you leave the app.
- Upright, the trackpad sits above the main keys. The portrait key bar and its key panel are gone; the full keyboard replaces them.
- Windows doesn't let any app send Ctrl+Alt+Del or Win+L, so those still have to be pressed on the PC.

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
