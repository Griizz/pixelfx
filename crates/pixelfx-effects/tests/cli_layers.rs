//! `render --sheet` leaves only the layer sheets of its own run next to its JSON.

use std::process::Command;

/// Runs `pixelfx render ice/snowflake-burst --sheet` into `dir` with `extra` args; its Back layer is drawn at seed 9 only.
fn render(dir: &std::path::Path, extra: &[&str]) {
    let out = Command::new(env!("CARGO_BIN_EXE_pixelfx"))
        .args(["render", "ice/snowflake-burst", "--sheet", "--out"])
        .arg(dir)
        .args(extra)
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
}

#[test]
fn a_layer_sheet_of_an_earlier_seed_is_removed() {
    let dir = std::env::temp_dir().join(format!("pixelfx-cli-layers-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    render(&dir, &["--seed", "9"]);
    assert!(dir.join("ice/snowflake-burst/snowflake-burst.back.png").exists(), "seed 9 no longer draws Back: pick another seed");
    render(&dir, &[]);
    let back = dir.join("ice/snowflake-burst/snowflake-burst.back.png");
    let json = std::fs::read_to_string(dir.join("ice/snowflake-burst/snowflake-burst.json")).unwrap();
    let stale = back.exists();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(!json.contains("snowflake-burst.back.png"), "default seed no longer skips Back: pick another seed");
    assert!(!stale, "the seed-9 Back sheet stayed next to a JSON that does not list it");
}
