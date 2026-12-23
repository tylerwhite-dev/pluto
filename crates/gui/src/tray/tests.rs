use super::*;

#[test]
fn detach_menu_item_sends_detach() {
    assert!(matches!(menu_action("detach"), Some(Action::Detach)));
}

#[test]
fn monochrome_tray() {
    for size in [16, 20, 24, 32] {
        for light_panel in [false, true] {
            for minutes in [5, 25, 45, 180] {
                let pixels = render(minutes, IconStyle { size, light_panel });
                assert_eq!(pixels.len(), (size * size * 4) as usize);
                let rgba = pixels.as_chunks::<4>().0;
                assert!(
                    rgba.iter()
                        .all(|p| p[3] == 0 || p[..3] == [if light_panel { 0 } else { 255 }; 3])
                );
                assert!(rgba.iter().filter(|p| p[3] == 0).count() > rgba.len() / 4);
                assert!(pixels[(size * 2 + 3) as usize] > 200);
            }
        }
    }
}
