//! How the built program starts when it gets no arguments.

use std::process::Command;

fn start(bus: Option<&str>) -> std::io::Result<(Option<i32>, String)> {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_ento-zon"));
    cmd.env_remove("ENTOMATICA_ADDON_BUS");
    if let Some(bus) = bus {
        cmd.env("ENTOMATICA_ADDON_BUS", bus);
    }
    let out = cmd.output()?;
    Ok((out.status.code(), String::from_utf8_lossy(&out.stderr).into_owned()))
}

#[test]
fn entomatica_starts_the_addon_without_arguments() -> std::io::Result<()> {
    let (code, err) = start(Some("no-such-folder/bus.json"))?;
    assert!(!err.contains("usage:"), "{err}");
    assert!(code.is_some_and(|c| c != 0 && c != 2), "{code:?}: {err}");
    Ok(())
}

#[test]
fn a_person_without_arguments_gets_the_usage() -> std::io::Result<()> {
    let (code, err) = start(None)?;
    assert!(err.contains("usage:"), "{err}");
    assert_eq!(code, Some(2));
    Ok(())
}
