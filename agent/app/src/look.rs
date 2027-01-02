//! What this app draws itself: its icon beside the clock, and the window
//! before its page is there. In one of two looks until the new one is out;
//! build.rs reads which from `look/native.xcconfig`.

pub const NEW: bool = cfg!(look_new);

/// The new look's `--paper` by day and by night (`look/tokens.css`, compared by
/// `look/look.test.ts`).
pub const PAPER: [u32; 2] = [0xfbfaf6, 0x191a1f];

/// `PAPER` as the window takes it.
pub fn paper(dark: bool) -> tauri::window::Color {
    let [_, r, g, b] = PAPER[usize::from(dark)].to_be_bytes();
    tauri::window::Color(r, g, b, 255)
}

#[cfg(not(look_new))]
mod icons {
    pub const OK: &[u8] = include_bytes!("../../assets/tray-ok.png");
    pub const WARN: &[u8] = include_bytes!("../../assets/tray-warn.png");
    pub const OFF: &[u8] = include_bytes!("../../assets/tray-off.png");
}
#[cfg(look_new)]
mod icons {
    use crate::os::ICONS;
    pub const OK: &[u8] = ICONS[0];
    pub const WARN: &[u8] = ICONS[1];
    pub const OFF: &[u8] = ICONS[2];
}
pub use icons::{OFF, OK, WARN};

#[cfg(test)]
mod tests {
    #[test]
    fn the_window_is_paper_by_day_and_night() {
        assert_eq!(super::paper(false).0, 0xfb);
        assert_eq!(super::paper(true).2, 0x1f);
    }

    #[test]
    fn each_state_has_its_own_picture() {
        let all = [super::OK, super::WARN, super::OFF].map(|i| {
            let image = tauri::image::Image::from_bytes(i).unwrap();
            assert_eq!(image.width(), image.height());
            image.rgba().to_vec()
        });
        assert!(all[0] != all[1] && all[1] != all[2] && all[0] != all[2]);
    }
}
