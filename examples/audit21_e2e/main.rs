#[path = "../support/mod.rs"]
mod support;

mod desktop;
mod files;
mod focus;
mod interrupted;
mod loading;
mod meanwhile;
mod motion;
mod notes;
mod outside;
mod panels;
mod release;
mod returned;
mod sorting;
mod startup;
mod timing;
mod zones;

use serde_json::{Value, json};
use std::{env, fs};
use support::{chord, click, clip, glide, menu, point, press, rect, run::*, scale, wait, windows, work};
use windows::Win32::{Foundation::HWND, UI::Input::KeyboardAndMouse::*};

const SCENES: [Scene; 93] = [
    ("docked", zones::docked),
    ("copies", zones::copy_beside),
    ("above", zones::copy_from_the_bar),
    ("shrink", zones::shrink_open),
    ("early", zones::drag_while_opening),
    ("band", zones::band_outside),
    ("mates", zones::escape_with_mates),
    ("loupe", zones::folded_magnifier),
    ("open", files::on_a_program),
    ("past", files::past_a_folder),
    ("binned", files::on_a_bin_shortcut),
    ("mixed", files::mixed_drag),
    ("clicks", motion::clicks),
    ("taps", motion::taps),
    ("motion", motion::switches),
    ("lively", motion::still_windows),
    ("share", desktop::mixed_from_a_portal),
    ("quiet", files::unrelated_changes),
    ("log", files::busy_log),
    ("drive", files::drive_root),
    ("question", panels::keys_on_a_question),
    ("held", panels::held_backspace),
    ("portal", panels::portal_deleted),
    ("rule", panels::rule_without_tab),
    ("layouts", panels::eleventh_layout),
    ("trayf4", panels::close_on_the_tray),
    ("arabic", notes::arabic),
    ("erase", notes::erased_letters),
    ("office", desktop::saved_by_office),
    ("away", desktop::desktop_away),
    ("onto", outside::onto_desktop_icons),
    ("moved", outside::pins_of_an_old_desktop),
    ("hidden", outside::hidden_while_explorer_restarts),
    ("late", outside::started_before_explorer),
    ("dawn", startup::announced_while_opening),
    ("taskbar", outside::taskbar_hides),
    ("follow", panels::settings_follow),
    ("dusk", outside::theme_under_a_question),
    ("drivelate", timing::drive_late),
    ("slip", timing::slipped_click),
    ("landing", timing::file_during_a_drag),
    ("flick", timing::flicked_right_click),
    ("arrow", timing::held_arrow),
    ("holding", timing::held_icon),
    ("alert", timing::alert_after_the_fences),
    ("reserved", timing::area_reserved_for_a_while),
    ("oldpin", timing::old_pin_to_a_portal),
    ("adopt", timing::import_without_the_old_pins),
    ("letgo", release::fence_let_go),
    ("gapgo", release::gap_let_go),
    ("icongo", release::icon_let_go),
    ("sprung", release::bar_during_a_drag),
    ("twice", release::age_clicked_twice),
    ("adrift", release::portal_gone_while_inside),
    ("offer", meanwhile::cloud_answered_late),
    ("leaving", meanwhile::quit_during_an_import),
    ("under", meanwhile::undo_under_a_message),
    ("rebuilt", meanwhile::menu_over_new_fences),
    ("older", meanwhile::answered_under_another),
    ("listed", meanwhile::list_under_a_message),
    ("again", interrupted::undo_with_an_alert),
    ("field", interrupted::prompt_under_a_message),
    ("appslate", interrupted::apps_under_a_message),
    ("absent", interrupted::order_of_a_missing_portal),
    ("columns", interrupted::pass_during_a_column_drag),
    ("reshaped", interrupted::area_changed_during_a_drag),
    ("rulegone", interrupted::rule_of_a_deleted_fence),
    ("typing", interrupted::name_typed_during_a_pass),
    ("logoff", interrupted::logoff_with_a_refused_name),
    ("notemenu", notes::undo_from_the_menu),
    ("notenew", notes::new_note_undone),
    ("peekback", focus::after_a_peek),
    ("undotwice", focus::undo_twice),
    ("menukeys", focus::keys_after_a_menu),
    ("writing", focus::alert_while_writing),
    ("sifting", focus::alert_while_filtering),
    ("homeward", focus::home_through_our_windows),
    ("beside", focus::settings_beside),
    ("menuhide", focus::hidden_with_a_menu),
    ("slowname", focus::click_after_a_rename),
    ("slowdir", loading::slow_folder),
    ("lanes", loading::slow_share),
    ("reborn", loading::portal_reborn),
    ("twicein", loading::folder_opened_twice),
    ("beneath", loading::searched_under_a_folder),
    ("sieve", sorting::what_may_not_leave),
    ("chatty", sorting::beside_a_chatty_file),
    ("latedesk", sorting::desktop_late),
    ("agedback", sorting::undone_age_rule),
    ("hopping", sorting::tabs_hopped),
    ("unread", sorting::tab_not_read_yet),
    ("steady", sorting::scroll_kept),
    ("giveback", returned::in_sight),
];

fn title(h: HWND) -> (i32, i32) {
    let r = rect(h);
    ((r.left + r.right) / 2, r.top + scale(support::bar_h()) / 2)
}

fn files_of(r: &Run, tab: u64) -> Vec<String> {
    let dir = r.data.join("fences").join(tab.to_string());
    let mut v: Vec<String> =
        fs::read_dir(dir).map_or(vec![], |d| d.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect());
    v.sort();
    v
}

fn main() {
    support::run::scenes("AUDIT21", &SCENES);
}
