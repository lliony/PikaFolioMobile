use image::{DynamicImage, ImageDecoder, ImageReader, Rgba, RgbaImage};
use pika_domain::*;
use pika_export::{export_to_file, CancelToken};
use pika_render::{compute_collage_plan, render_border, render_collage};
fn fixture() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../design-demos/assets/photo-kyoto.jpg")
}
#[test]
fn vectors() {
    for brand in [
        "leica",
        "hasselblad",
        "nikon",
        "sony",
        "canon",
        "apple",
        "fujifilm",
    ] {
        let s = BorderSpec {
            kind: BorderType::Brand,
            caption: CaptionOptions {
                enabled: true,
                text: "M11    35 mm   ƒ/2.8    ISO 160".into(),
            },
            style: FrameStyle {
                brand: Some(brand.into()),
                ..Default::default()
            },
            ..Default::default()
        };
        let (img, p) = render_border(DynamicImage::new_rgb8(960, 720), &s, 0).unwrap();
        let a = p.caption.unwrap();
        let band = image::imageops::crop_imm(&img, a.x, a.y, a.w, a.h).to_image();
        assert!(
            band.enumerate_pixels()
                .any(|(x, _, c)| x < a.w / 5 && c[1] < 200),
            "{brand}"
        );
        assert!(
            band.enumerate_pixels()
                .filter(|(x, _, c)| *x > a.w / 3 && c[0] > 20 && c[0] < 240)
                .count()
                > 30
        );
    }
}
#[test]
fn profiles_and_webp() {
    let dir = tempfile::tempdir().unwrap();
    for (ext, format, marker) in [
        ("png", ExportFormat::Png, "iCCP"),
        ("jpg", ExportFormat::Jpg, "ICC_PROFILE"),
        ("webp", ExportFormat::Webp, "ICCP"),
    ] {
        let dest = dir.path().join(format!("p3.{ext}"));
        let opts = ExportOptions {
            format,
            color_space: ColorSpace::DisplayP3,
            target_long_edge: 360,
            ..Default::default()
        };
        export_to_file(
            &fixture(),
            &dest,
            &BorderSpec::default(),
            &opts,
            &CancelToken::default(),
        )
        .unwrap();
        let bytes = std::fs::read(&dest).unwrap();
        assert!(bytes.windows(marker.len()).any(|v| v == marker.as_bytes()));
        let icc = ImageReader::open(&dest)
            .unwrap()
            .into_decoder()
            .unwrap()
            .icc_profile()
            .unwrap()
            .unwrap();
        assert_eq!(&icc[36..40], b"acsp");
        let expected = moxcms::ColorProfile::new_display_p3().encode().unwrap();
        assert_eq!(icc[..24], expected[..24]);
        assert_eq!(&icc[24..36], &[7, 234, 0, 12, 0, 27, 0, 0, 0, 0, 0, 0]);
        assert_eq!(icc[36..], expected[36..]);
        assert_eq!(image::open(&dest).unwrap().width(), 360);
    }
}
#[test]
fn watermark_and_masks() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("mark.png");
    let png = path.to_str().unwrap();
    let red = Rgba([255, 0, 0, 255]);
    RgbaImage::from_pixel(32, 16, red).save(&path).unwrap();
    let mut s = BorderSpec {
        kind: BorderType::Solid,
        style: FrameStyle {
            watermark_png: Some(png.into()),
            ..Default::default()
        },
        ..Default::default()
    };
    for outside in [true, false] {
        s.watermark.outside = outside;
        let (img, p) = render_border(DynamicImage::new_rgb8(400, 300), &s, 0).unwrap();
        let (x, y, _) = img.enumerate_pixels().find(|(_, _, c)| **c == red).unwrap();
        assert!(x > 300);
        assert_eq!(y >= p.photo.y + p.photo.h, outside);
    }
    s.kind = BorderType::Popout;
    s.style.watermark_png = None;
    s.style.mask_png = Some(png.into());
    let (img, p) = render_border(DynamicImage::new_rgb8(400, 300), &s, 0).unwrap();
    assert_eq!(img.get_pixel(200, p.photo.y - 5)[0], 0);
    std::fs::write(&path, b"bad").unwrap();
    assert!(pika_render::load_png(png).is_err());
    std::fs::File::create(&path)
        .unwrap()
        .set_len(10 * 1024 * 1024 + 1)
        .unwrap();
    assert!(matches!(
        pika_render::load_png(png),
        Err(PikaError::Invalid(_))
    ));
    image::GrayImage::new(4001, 4000).save(&path).unwrap();
    assert!(matches!(
        pika_render::load_png(png),
        Err(PikaError::Invalid(_))
    ));
}
#[test]
fn distinct_frames() {
    use BorderType::*;
    let source = image::open(fixture()).unwrap();
    let mut seen = std::collections::HashSet::new();
    for kind in [
        None, Solid, Brand, Polaroid, Film, Poster, Floating, Torn, FilmScan, Travel, Journey,
        CameraFlip, FujiRecipe, Popout,
    ] {
        let s = BorderSpec {
            kind,
            caption: CaptionOptions {
                enabled: true,
                text: "LEICA M11".into(),
            },
            ..Default::default()
        };
        let (img, p) = render_border(source.clone(), &s, 360).unwrap();
        assert_eq!(img.dimensions(), (p.canvas_width, p.canvas_height));
        assert!(seen.insert(img.into_raw()), "{kind:?}");
    }
}
#[test]
fn layouts_and_limits() {
    use CollageLayout::*;
    let mut s = CollageSpec {
        layout: Grid,
        background: [0; 4],
        margin: 8,
        gap: 4,
        long_edge: 360,
        vertical: false,
        layers: vec![],
        aspects: vec![0.6, 1.8, 1.2],
    };
    let mut seen = std::collections::HashSet::new();
    for layout in [
        Grid,
        Strip,
        Auto,
        Masonry,
        Freeform,
        Magazine,
        BackdropStrip,
    ] {
        s.layout = layout;
        let (img, p) = render_collage(3, &s, |i| {
            Ok(DynamicImage::ImageRgba8(RgbaImage::from_pixel(
                32,
                32,
                Rgba([i as u8 * 50, 55, 123, 255]),
            )))
        })
        .unwrap();
        assert_eq!(p.cells.len(), 3);
        assert!(seen.insert(img.into_raw()), "{layout:?}");
    }
    s.aspects.clear();
    assert!(compute_collage_plan(8, &s).is_err());
    s.layout = Magazine;
    assert!(compute_collage_plan(2, &s).is_err());
    s.layout = Freeform;
    s.layers = vec![
        Layer {
            x: 0.4,
            y: 0.6,
            scale: 0.5,
            degrees: 35.
        };
        3
    ];
    assert_eq!(compute_collage_plan(3, &s).unwrap().cells[0].w, 172);
    for edge in [5000, 6145] {
        s.long_edge = edge;
        assert!(compute_collage_plan(3, &s).is_err());
    }
}
