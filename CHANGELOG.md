# Changelog

## 0.1.6

- The PC app's window has no Windows frame. Its own title bar holds the logo and PC name, and you drag it to move the window. A double-click maximizes or restores it.
- Settings is an icon in the top right corner, next to new minimize, maximize and close buttons. Close still keeps Remote Cursor running in the tray.
- The connected phone no longer shows in the title bar. The Connected phone card still shows it.
- Only the PC app changed. It works with the 0.1.2 to 0.1.5 phone apps, but updating both is fine.

## 0.1.5

- The PC app has a Settings button in its title bar. It opens a Settings panel with Corners and a Check for updates button. Close it with the X, Esc, or a click beside it.
- The title bar shows the connected phone with a green dot, or "No phone connected". On a narrow window it keeps only the dot and the gear.
- Corners moved from the PC app's main page into Settings. Your choice is kept.
- Only the PC app changed. It works with the 0.1.2 to 0.1.4 phone apps, but updating both is fine.

## 0.1.4

- Keys, mouse buttons and other buttons look pressed only while your finger is on them. Nothing stays highlighted after you let go. Caps Lock lights and locked modifier keys still show their state.
- The trackpad's edge stops lighting up as soon as you lift your finger.
- On the phone, the title bar of Settings and the other pages stays at the top while the page scrolls.
- The PC app opens in a wider window and uses it: pairing on the left, the connected phone, paired phones and activity on the right. The title bar and footer stay put, and a narrow window goes back to one column with the connected phone first.
- The activity list on the PC no longer jumps back to the top every 30 seconds.
- Long PC names no longer push the title bar out of shape.
- Corners are less rounded. Pick Square, Slight, Medium or Round under Corners: in the phone's Settings, and in the Look card of the PC app. Round is the old look.
- The phone and PC apps work together from 0.1.2 on, so you can update them in any order.

## 0.1.3

- The middle mouse button now sits in the middle, between the left and right buttons, in every layout.
- Layouts: pick one in Settings. Standard, Typing (bigger keys), Big trackpad, Mirrored (keyboard and trackpad swapped, scroll strip on the right), or My layout.
- Make your own layout: tap the layout button at the top of the control screen, then drag the bar between the keyboard and trackpad to resize them, swap them, move the scroll strip left or right or hide it, put the mouse buttons above or below the trackpad or hide them, and set the trackpad's width. Upright and sideways keep their own layouts.
- The phone can vibrate briefly when a key or mouse button goes down. Turn it off in Settings.
- Fixed: held modifiers now apply to the scroll strip and the middle button, so Ctrl and the scroll strip zooms.
- Fixed: a mouse button could stay down if Android took the touch away mid-press.
- Fixed: the keypads button showed upright with the trackpad, where the keypads never fit.
- Only the phone app changed. It works with the 0.1.2 PC app, but updating both is fine.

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
