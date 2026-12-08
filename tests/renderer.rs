//! The launcher's "3D accelerator" row: it reads and writes the game's own setting
//! (GeneralParameters + 0xe6 in the game's key of registry.txt), keeping the rest; before the
//! game has settings (its first start) the choice waits in "Accelerator".

use win32::Game;
use win32::platform::advapi32;

fn saved(dir: &std::path::Path, name: &str) -> Option<String> {
    let text = std::fs::read_to_string(dir.join("registry.txt")).ok()?;
    text.lines()
        .find_map(|l| l.strip_prefix(&format!("{name} = ")).map(str::to_string))
}

#[test]
fn accelerator_row_reads_and_writes_general_parameters() {
    let dir = std::env::temp_dir().join(format!("urp_renderer_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    win32::game::set(&ultimate_race_rust::GAME);
    win32::platform::set_game_dir(dir.clone());

    let pages = ultimate_race_rust::GAME.options();
    let row = pages
        .iter()
        .flat_map(|p| &p.rows)
        .find(|r| r.name == "3D accelerator")
        .expect("the row");
    assert!(row.launcher_only);
    let screen = (1920, 1080);
    let (names, cur) = row.saved_choices(screen).unwrap();
    assert_eq!(names[cur], "3dfx Voodoo");
    let pvr = names.iter().position(|n| n == "PowerVR").unwrap();

    // before the game's first start: the choice waits
    row.choose_saved(pvr, screen);
    assert_eq!(row.saved_choices(screen).unwrap().1, pvr);
    assert_eq!(ultimate_race_rust::accelerator_chosen(), Some(3));

    // the game's settings (a made-up GeneralParameters: 3DFX at 0xe6, a marker elsewhere)
    let mut gp = vec![0u8; 0x252];
    gp[0xe6] = 2;
    gp[0x10] = 0x5a;
    advapi32::set_value("", "GeneralParameters", 3, &gp);
    assert_eq!(names[row.saved_choices(screen).unwrap().1], "3dfx Voodoo");
    row.choose_saved(pvr, screen);
    assert_eq!(row.saved_choices(screen).unwrap().1, pvr);
    assert_eq!(ultimate_race_rust::accelerator_chosen(), None);

    let hex = saved(&dir, "GeneralParameters").expect("saved");
    let hex = hex.split(':').nth(1).unwrap();
    let bytes: Vec<u8> = (0..hex.len() / 2)
        .map(|k| u8::from_str_radix(&hex[2 * k..2 * k + 2], 16).unwrap())
        .collect();
    assert_eq!(bytes.len(), gp.len());
    assert_eq!(&bytes[0xe6..0xea], &3u32.to_le_bytes());
    assert_eq!(bytes[0x10], 0x5a);
    let _ = std::fs::remove_dir_all(&dir);
}
