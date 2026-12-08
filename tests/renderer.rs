//! The launcher's "3D accelerator" row: it reads and writes the game's own setting
//! (GeneralParameters + 0xe6 in the game's key of registry.txt), keeping the rest.

use win32::Game;

#[test]
fn accelerator_row_reads_and_writes_general_parameters() {
    let dir = std::env::temp_dir().join(format!("urp_renderer_test_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    // a made-up GeneralParameters: 0x252 bytes, 3DFX (2) at 0xe6, a marker elsewhere
    let mut gp = vec![0u8; 0x252];
    gp[0xe6] = 2;
    gp[0x10] = 0x5a;
    let hex: String = gp.iter().map(|b| format!("{b:02x}")).collect();
    std::fs::write(
        dir.join("registry.txt"),
        format!(
            "{}\nGeneralParameters = hex(7):{hex}\n",
            r"[HKEY_LOCAL_MACHINE\Software\Microprose\Ultim@te Race Pro]"
        ),
    )
    .unwrap();
    win32::game::set(&ultimate_race_rust::GAME);
    win32::platform::set_game_dir(dir.clone());

    let pages = ultimate_race_rust::GAME.options();
    let row = pages
        .iter()
        .flat_map(|p| &p.rows)
        .find(|r| r.name == "3D accelerator")
        .expect("the row");
    assert!(row.launcher_only);
    let (names, cur) = row.saved_choices((1920, 1080)).unwrap();
    assert_eq!(names[cur], "3dfx Voodoo");

    let pvr = names.iter().position(|n| n == "PowerVR").unwrap();
    row.choose_saved(pvr, (1920, 1080));
    assert_eq!(row.saved_choices((1920, 1080)).unwrap().1, pvr);
    let text = std::fs::read_to_string(dir.join("registry.txt")).unwrap();
    let saved = text
        .lines()
        .find_map(|l| l.strip_prefix("GeneralParameters = hex(7):"))
        .expect("saved");
    let bytes: Vec<u8> = (0..saved.len() / 2)
        .map(|k| u8::from_str_radix(&saved[2 * k..2 * k + 2], 16).unwrap())
        .collect();
    assert_eq!(bytes.len(), gp.len());
    assert_eq!(&bytes[0xe6..0xea], &3u32.to_le_bytes());
    assert_eq!(bytes[0x10], 0x5a);
    let _ = std::fs::remove_dir_all(&dir);
}
