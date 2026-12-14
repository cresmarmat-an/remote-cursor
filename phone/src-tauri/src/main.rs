// Desktop entry, for trying the phone app on a computer during development.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    remote_cursor_phone_lib::run()
}
