fn main() {
    tauri_build::build();
    #[cfg(windows)]
    second_icon();
}

/// The second app icon (dark Pubbi, for light taskbars) at ID 32513, after tauri-build's 32512, so a shortcut's Change Icon offers
/// both and the first stays the default. Written as a .res file straight away: its images need their own IDs (201…), since
/// tauri-build's are numbered from 1 and the linker refuses two of the same, and rc.exe takes no raw icon images.
#[cfg(windows)]
fn second_icon() {
    let src = "icons/icon-dark.ico";
    println!("cargo:rerun-if-changed={src}");
    let ico = std::fs::read(src).expect("icons/icon-dark.ico");
    let u16at = |i: usize| u16::from_le_bytes([ico[i], ico[i + 1]]);
    let u32at = |i: usize| u32::from_le_bytes([ico[i], ico[i + 1], ico[i + 2], ico[i + 3]]);
    // one resource: header (numeric type and name, so 32 bytes) and its data, each padded to 4 bytes
    let entry = |res: &mut Vec<u8>, ty: u16, id: u16, data: &[u8]| {
        for v in [data.len() as u32, 32] { res.extend_from_slice(&v.to_le_bytes()); }
        for v in [0xFFFF, ty, 0xFFFF, id] { res.extend_from_slice(&u16::to_le_bytes(v)); }
        res.extend_from_slice(&0u32.to_le_bytes()); // data version
        for v in [0x1010u16, 0x0409] { res.extend_from_slice(&v.to_le_bytes()); } // moveable + discardable, en-US like tauri-build's
        res.extend_from_slice(&[0; 8]); // version, characteristics
        res.extend_from_slice(data);
        while res.len() % 4 != 0 { res.push(0); }
    };
    let mut res = vec![0u8, 0, 0, 0, 32, 0, 0, 0, 0xFF, 0xFF, 0, 0, 0xFF, 0xFF, 0, 0]; // the empty first entry
    res.resize(32, 0);
    let n = u16at(4) as usize;
    let mut group = vec![0u8, 0, 1, 0];
    group.extend_from_slice(&(n as u16).to_le_bytes());
    for k in 0..n {
        let e = 6 + k * 16;
        let (size, at, id) = (u32at(e + 8) as usize, u32at(e + 12) as usize, 201 + k as u16);
        entry(&mut res, 3, id, &ico[at..at + size]); // RT_ICON
        group.extend_from_slice(&ico[e..e + 12]); // width, height, colours, reserved, planes, bits, bytes
        group.extend_from_slice(&id.to_le_bytes());
    }
    entry(&mut res, 14, 32513, &group); // RT_GROUP_ICON
    let f = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("dark-icon.res");
    std::fs::write(&f, res).unwrap();
    println!("cargo:rustc-link-arg-bins={}", f.display());
}
