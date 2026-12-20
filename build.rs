//! Records which build this is, for the About window, and on Windows embeds
//! the icon and version details in the .exe.

use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn git(args: &[&str]) -> Option<String> {
    let out = Command::new("git").args(args).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Days since 1970-01-01 to (year, month, day), proleptic Gregorian.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

fn main() {
    let hash = git(&["rev-parse", "--short", "HEAD"]).unwrap_or_else(|| "unknown".into());
    let modified = git(&["status", "--porcelain", "--untracked-files=no"]).is_some_and(|s| !s.is_empty());
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let (y, m, d) = civil_from_days(secs.div_euclid(86_400));
    let (hh, mm) = (secs.rem_euclid(86_400) / 3600, secs.rem_euclid(3600) / 60);

    println!("cargo:rustc-env=BUILD_GIT_HASH={hash}{}", if modified { " (modified)" } else { "" });
    println!("cargo:rustc-env=BUILD_DATE={y:04}-{m:02}-{d:02} {hh:02}:{mm:02} UTC");
    for path in [".git/HEAD", ".git/index", ".git/refs/heads", "src", "build.rs", "HELP.md"] {
        println!("cargo:rerun-if-changed={path}");
    }
    windows_resources();
}

/// The .exe's icon and details for Explorer. The icon is drawn by the app
/// itself (`better_solitaire --write-ico <file>`), so a release build is
/// two steps: build, write the .ico, then build again with
/// BETTER_SOLITAIRE_ICO naming it (see .github/workflows/build.yml).
/// Without it the .exe just has no icon of its own; the window still sets
/// one when it opens.
fn windows_resources() {
    println!("cargo:rerun-if-env-changed=BETTER_SOLITAIRE_ICO");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    res.set("ProductName", "Better Solitaire");
    res.set("FileDescription", "Better Solitaire");
    let ico = std::env::var("BETTER_SOLITAIRE_ICO").ok();
    if let Some(ico) = &ico {
        println!("cargo:rerun-if-changed={ico}");
        res.set_icon(ico);
    }
    match res.compile() {
        Ok(()) => {}
        // A release build asked for the icon: don't ship without it.
        Err(e) if ico.is_some() => panic!("couldn't add the Windows icon: {e}"),
        // Otherwise (say, cross-checking from another OS without the
        // resource compiler) the game works fine without them.
        Err(e) => println!("cargo:warning=couldn't add the Windows resources: {e}"),
    }
}
