#[path = "../support/mod.rs"]
mod support;

mod desktop;
mod fences;
mod files;
mod living;
mod panels;

use serde_json::{Value, json};
use std::{env, fs};
use support::{chord, click, clip, dump::dump, menu, point, rect, run::*, scale, wait, windows, work};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

const SCENES: [Scene; 22] = [
    ("browse", fences::switch_while_browsing),
    ("select", fences::menus_of_two_fences),
    ("side", fences::revealed_side_bar),
    ("moved", fences::moved_by_windows),
    ("wheel", fences::touchpad),
    ("emoji", fences::emoji),
    ("rename", fences::rename_then_switch),
    ("apps", panels::apps_arrive),
    ("chips", panels::many_chips),
    ("altf4", panels::alt_f4),
    ("message", panels::message_over_menu),
    ("escape", panels::escape_before_message),
    ("servers", files::servers),
    ("paste", files::paste),
    ("migrate", desktop::migration_error),
    ("blind", desktop::blind),
    ("explorer", desktop::explorer_dies),
    ("desk", desktop::desktop_moved),
    ("far", desktop::other_drive),
    ("wall", fences::other_screen),
    ("paper", desktop::new_papers),
    ("living", living::animated),
];

fn main() {
    support::run::scenes("AUDIT20", &SCENES);
}
