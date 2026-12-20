const ICON_PIXELS: &[u8; 65536] = include_bytes!("avatar.rgba");
fn widescreen(width: f32, height: f32) -> [f32; 2] {
    let scale = ((width - 32.) / 16.)
        .min((height - 65.) / 9.)
        .min(90.)
        .floor()
        .max(1.);
    [16. * scale, 9. * scale]
}
fn initial_size() -> [f32; 2] {
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        extern "system" {
            fn SystemParametersInfoW(action: u32, param: u32, data: *mut i32, flags: u32) -> i32;
            fn GetDpiForSystem() -> u32;
        }
        let mut rc = [0i32; 4];
        if unsafe { SystemParametersInfoW(48, 0, rc.as_mut_ptr(), 0) } != 0 {
            let dpi = unsafe { GetDpiForSystem() }.max(96) as f32 / 96.;
            return widescreen((rc[2] - rc[0]) as f32 / dpi, (rc[3] - rc[1]) as f32 / dpi);
        }
    }
    [1280., 720.]
}
#[test]
fn aspect_ratio() {
    for (w, h) in [(1920., 1040.), (1366., 728.), (1280., 720.), (1024., 680.)] {
        let [x, y] = widescreen(w, h);
        assert_eq!(x * 9., y * 16.);
        assert!(x < w && y < h);
    }
}
