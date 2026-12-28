//! Writes out/type.png: a page of type, to look at.
use interp_gfx::*;

fn main() {
    let fonts = vec![
        Font::new(include_bytes!("../../../assets/fonts/Spectral-Regular.ttf")),
        Font::new(include_bytes!("../../../assets/fonts/Spectral-Italic.ttf")),
        Font::new(include_bytes!("../../../assets/fonts/CourierPrime-Regular.ttf")),
        Font::new(include_bytes!("../../../assets/fonts/Kalam-Regular.ttf")),
    ];
    let (gpu, _) = Gpu::new(|_| None, true).unwrap();
    println!("{}", gpu.name());
    let mut p = Painter::new(&gpu, FORMAT);
    let mut c = Canvas::new(1000.0, 640.0);
    let bone = Color::hex(0xe9e0cc);
    let mut y = 30.0;
    for (f, s) in [(0, 15.0), (0, 20.0), (0, 28.0), (1, 20.0), (2, 18.0), (3, 20.0), (0, 48.0)] {
        y += c.write(
            &fonts,
            "AVATAR, Tomorrow. \u{201c}I was at the landing when the bell went,\u{201d} he said, 22.41.",
            Style::new(FontId(f), s, bone),
            40.0,
            y,
            900.0,
        ) + 12.0;
    }
    c.round(Rect::new(40.0, y, 240.0, 90.0), Color::hex(0x3c4a44), 8.0);
    c.outline(Rect::new(300.0, y, 240.0, 90.0), Color::hex(0xd6a24a), 8.0, 2.0);
    c.glow(Rect::new(600.0, y + 30.0, 30.0, 30.0), Color::hex(0xd0301c), 15.0, 14.0);
    c.round(Rect::new(605.0, y + 35.0, 20.0, 20.0), Color::hex(0xff5a40), 10.0);
    c.stroke((680.0, y), (940.0, y + 90.0), 2.0, bone);
    let t = gpu.target(1000, 640);
    p.paint(&gpu, &fonts, &c, &t.create_view(&Default::default()), Some(Color::hex(0x14130f)));
    std::fs::create_dir_all("out").unwrap();
    write_png("out/type.png".as_ref(), 1000, 640, &gpu.read(&t)).unwrap();
}
