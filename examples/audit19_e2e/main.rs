#[path = "../support/mod.rs"]
mod support;

mod bare;
mod fence;
mod files;
mod panels;

use serde_json::{Value, json};
use std::{env, fs};
use support::{chord, click, clip, point, poll, rect, run::*, scale, wait, windows, work};
use windows::Win32::{
    Foundation::{HWND, RECT},
    UI::Input::KeyboardAndMouse::*,
};

const SCENES: [Scene; 18] = [
    ("drop", files::onto_program),
    ("journal", files::journal),
    ("held", files::held),
    ("clip", files::clipboard),
    ("locate", files::locate),
    ("tabs", fence::missing_portal),
    ("roll", fence::early_roll),
    ("filter", fence::filter_system),
    ("browse", fence::filter_browsing),
    ("moveto", fence::move_system),
    ("rolled", fence::keyboard_roll),
    ("wheel", fence::small_wheel),
    ("bare", bare::all),
    ("search", panels::search),
    ("outside", panels::outside),
    ("rules", panels::rules),
    ("chips", panels::chips),
    ("cloud", panels::cloud),
];

fn main() {
    support::run::scenes("AUDIT19", &SCENES);
}
