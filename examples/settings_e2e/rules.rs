use super::{Ui, f, prompt};
use serde_json::json;

pub fn rules(u: &mut Ui) {
    u.page(9);
    u.row("Automatically sort new desktop files");
    u.check(u.until(|c| c["auto_sort"] == true), "Sorting rules → automatic sorting toggles");
    u.row("Automatically sort new desktop files");
    u.until(|c| c["auto_sort"] == false);
    u.row("Docs*");
    u.pick(&["Images"]);
    u.check(u.until(|c| f(c, 0, "tabs")[0]["kinds"] == json!(["Images"])), "Sorting rules → a fence row picks the file types it takes");
    u.row("Add a rule by name");
    prompt("*.e2e");
    u.pick(&["Archive"]);
    u.check(u.until(|c| c["name_rules"] == json!([{"pattern": "*.e2e", "fence": 2, "tab": 2}])), "Add a rule by name: pattern, then fence");
    u.row("*.e2e");
    u.pick(&["Edit the name pattern"]);
    prompt("*.log");
    u.check(u.until(|c| c["name_rules"][0]["pattern"] == "*.log"), "a name rule's pattern can be edited");
    u.row("*.log");
    u.pick(&["Change the destination fence", "Docs"]);
    u.check(u.until(|c| c["name_rules"][0]["fence"] == 1), "a name rule's fence can be changed");
    u.row("*.log");
    u.pick(&["Delete rule"]);
    u.check(u.until(|c| c["name_rules"].as_array().is_none_or(|a| a.is_empty())), "a name rule can be deleted");
    u.row("Add a rule by age");
    u.pick(&["Docs"]);
    u.pick(&["Older than 60 days"]);
    u.pick(&["Archive"]);
    let age = json!({"days": 60, "fence": 2, "tab": 2});
    u.check(u.until(|c| f(c, 0, "tabs")[0]["expire"] == age), "Add a rule by age: fence, age, destination");
    u.row("Docs · Older*");
    u.pick(&["Older than 60 days"]);
    u.pick(&["Older than 90 days"]);
    u.check(u.until(|c| f(c, 0, "tabs")[0]["expire"]["days"] == 90), "an age rule's age can be changed");
    u.row("Docs · Older*");
    u.pick(&["Delete rule"]);
    u.check(u.until(|c| f(c, 0, "tabs")[0]["expire"].is_null()), "an age rule can be deleted");
}

pub fn privacy(u: &mut Ui) {
    u.page(11);
    u.row("Privacy mode");
    let on = u.until(|c| c["privacy"]["on"] == true);
    u.row("Hide the fence titles");
    let titles = u.until(|c| c["privacy"]["titles"] == true);
    u.row("Show them");
    u.pick(&["Never"]);
    let never = u.until(|c| c["privacy"]["reveal"] == "Never");
    u.row("Privacy mode");
    u.check(on && titles && never && u.until(|c| c["privacy"]["on"] == false), "Privacy → mode, titles and reveal are saved");
}
