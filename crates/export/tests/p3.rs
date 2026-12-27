use image::{metadata::Orientation, ImageDecoder, ImageEncoder, ImageReader};
use pika_domain::*;
use pika_export::*;
use std::fs::{self, File};
#[test]
fn exif_and_privacy() {
    let dir = tempfile::tempdir().unwrap();
    let chunk = b"II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0";
    for ext in ["jpg", "png"] {
        let input = dir.path().join(format!("input.{ext}"));
        let f = File::create(&input).unwrap();
        if ext == "jpg" {
            let mut enc = image::codecs::jpeg::JpegEncoder::new(f);
            enc.set_exif_metadata(chunk.to_vec()).unwrap();
            enc.write_image(&[55; 36], 4, 3, image::ExtendedColorType::Rgb8)
                .unwrap()
        } else {
            let mut enc = image::codecs::png::PngEncoder::new(f);
            enc.set_exif_metadata(chunk.to_vec()).unwrap();
            enc.write_image(&[55; 36], 4, 3, image::ExtendedColorType::Rgb8)
                .unwrap()
        }
        for format in [ExportFormat::Jpg, ExportFormat::Png, ExportFormat::Webp] {
            for preserve_exif in [true, false] {
                let output = dir.path().join(format!("{ext}-{format:?}-{preserve_exif}"));
                export_to_file(
                    &input,
                    &output,
                    &Default::default(),
                    &ExportOptions {
                        format,
                        preserve_exif,
                        ..Default::default()
                    },
                    &Default::default(),
                )
                .unwrap();
                let mut dec = ImageReader::open(output)
                    .unwrap()
                    .with_guessed_format()
                    .unwrap()
                    .into_decoder()
                    .unwrap();
                assert_eq!(dec.dimensions(), (3, 4));
                let exif = dec.exif_metadata().unwrap();
                assert_eq!(exif.is_some(), preserve_exif);
                if let Some(bytes) = exif {
                    assert_eq!(
                        Orientation::from_exif_chunk(&bytes),
                        Some(Orientation::NoTransforms)
                    );
                }
            }
        }
    }
}
#[test]
fn tiff_precision_and_icc() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("input.png");
    image::ImageBuffer::from_pixel(40, 24, image::Rgb([12345u16, 54321, 8888]))
        .save(&src)
        .unwrap();
    for color_space in [
        ColorSpace::Srgb,
        ColorSpace::AdobeRgb,
        ColorSpace::DisplayP3,
    ] {
        let path = dir.path().join(format!("{color_space:?}.tiff"));
        let opts = ExportOptions {
            color_space,
            format: ExportFormat::Tiff16,
            ..Default::default()
        };
        for spec in [
            BorderSpec {
                kind: BorderType::Film,
                ..Default::default()
            },
            BorderSpec {
                caption: CaptionOptions {
                    enabled: true,
                    ..Default::default()
                },
                ..Default::default()
            },
            BorderSpec {
                watermark: WatermarkOptions {
                    text: "x".into(),
                    ..Default::default()
                },
                ..Default::default()
            },
        ] {
            assert!(matches!(
                export_to_file(&src, &path, &spec, &opts, &Default::default()),
                Err(PikaError::Unsupported(_))
            ))
        }
        export_to_file(&src, &path, &Default::default(), &opts, &Default::default()).unwrap();
        assert_eq!(&fs::read(&path).unwrap()[..4], b"II*\0");
        let mut d = tiff::decoder::Decoder::new(File::open(&path).unwrap()).unwrap();
        assert_eq!(d.colortype().unwrap(), tiff::ColorType::RGB(16));
        let bytes = d.get_tag_u8_vec(tiff::tags::Tag::IccProfile).unwrap();
        assert_eq!(&bytes[36..40], b"acsp");
        if color_space == ColorSpace::Srgb {
            assert_eq!(
                image::open(path).unwrap().into_rgb16().get_pixel(0, 0)[0],
                12345
            )
        }
    }
}
#[test]
fn motion_and_live() {
    let dir = tempfile::tempdir().unwrap();
    let jpg = dir.path().join("still.jpg");
    image::RgbImage::new(80, 40).save(&jpg).unwrap();
    let mp4 = dir.path().join("clip.mp4");
    let bytes = b"\0\0\0\x10ftypisom\0\0\0\0\0\0\0\x08mdat";
    fs::write(&mp4, bytes).unwrap();
    let path = dir.path().join("motion.jpg");
    pack_motion_photo(&jpg, &mp4, &path, 500000).unwrap();
    assert_eq!(
        inspect_motion_photo(&path).unwrap(),
        (bytes.len() as u64, 500000)
    );
    assert!(fs::read(&path).unwrap().ends_with(bytes));
    assert_eq!(image::open(&path).unwrap().width(), 80);
    assert!(pack_motion_photo(&jpg, &mp4, &jpg, 1).is_err());
    let live = dir.path().join("live.jpg");
    tag_live_photo_still(&jpg, &live, "abc-123").unwrap();
    assert!(String::from_utf8_lossy(&fs::read(&live).unwrap())
        .contains("com.apple.quicktime.content.identifier=\"abc-123\""));
    assert!(inspect_motion_photo(&live).is_err());
    fs::OpenOptions::new()
        .write(true)
        .open(&path)
        .unwrap()
        .set_len(100)
        .unwrap();
    assert!(inspect_motion_photo(&path).is_err());
}

#[test]
fn popout_lifts_only_masked_subject() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("alpha.png");
    let mask = image::RgbaImage::from_fn(400, 300, |x, y| {
        image::Rgba([
            255,
            255,
            255,
            if (160..240).contains(&x) && y < 80 {
                255
            } else {
                0
            },
        ])
    });
    mask.save(&path).unwrap();
    let src = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
        400,
        300,
        image::Rgb([175, 20, 32]),
    ));
    let mut spec = BorderSpec {
        kind: BorderType::Popout,
        ..Default::default()
    };
    let (plain, plan) = pika_render::render_border(src.clone(), &spec, 0).unwrap();
    spec.style.mask_png = Some(path.to_string_lossy().into_owned());
    let (lifted, masked_plan) = pika_render::render_border(src, &spec, 0).unwrap();
    assert_eq!(plan, masked_plan);
    let y = plan.photo.y - 8;
    assert_eq!(
        plain.get_pixel(plan.photo.x + 40, y),
        lifted.get_pixel(plan.photo.x + 40, y)
    );
    let x = plan.photo.x + 200;
    assert_ne!(plain.get_pixel(x, y), lifted.get_pixel(x, y));
    assert_eq!(lifted.get_pixel(x, y).0, [175, 20, 32, 255]);
}

#[test]
fn d65_primaries_and_profiles() {
    use moxcms::ColorProfile;
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("input.png");
    image::RgbImage::from_fn(16, 16, |x, _| {
        image::Rgb(if x < 8 { [255, 0, 0] } else { [0, 255, 0] })
    })
    .save(&src)
    .unwrap();
    for (color_space, profile, red, green) in [
        (
            ColorSpace::Srgb,
            ColorProfile::new_srgb(),
            [65535, 0, 0],
            [0, 65535, 0],
        ),
        (
            ColorSpace::DisplayP3,
            ColorProfile::new_display_p3(),
            [60128, 13126, 9081],
            [30041, 64569, 19549],
        ),
        (
            ColorSpace::AdobeRgb,
            ColorProfile::new_adobe_rgb(),
            [56268, 0, 0],
            [37025, 65535, 15363],
        ),
    ] {
        let path = dir.path().join(format!("{color_space:?}.tiff"));
        let opts = ExportOptions {
            color_space,
            format: ExportFormat::Tiff16,
            ..Default::default()
        };
        export_to_file(&src, &path, &Default::default(), &opts, &Default::default()).unwrap();
        let mut d = tiff::decoder::Decoder::new(File::open(&path).unwrap()).unwrap();
        let bytes = d.get_tag_u8_vec(tiff::tags::Tag::IccProfile).unwrap();
        let expected = profile.encode().unwrap();
        assert_eq!(bytes[..24], expected[..24]);
        assert_eq!(bytes[36..], expected[36..]);
        let img = image::open(path).unwrap().into_rgb16();
        assert_eq!(img.get_pixel(0, 0).0, red, "{color_space:?}");
        assert_eq!(img.get_pixel(15, 0).0, green, "{color_space:?}");
        if color_space == ColorSpace::DisplayP3 {
            let png = dir.path().join("wide.png");
            export_to_file(
                &src,
                &png,
                &Default::default(),
                &ExportOptions {
                    format: ExportFormat::Png,
                    ..opts
                },
                &Default::default(),
            )
            .unwrap();
            assert_eq!(
                ImageReader::open(&png)
                    .unwrap()
                    .into_decoder()
                    .unwrap()
                    .icc_profile()
                    .unwrap()
                    .unwrap(),
                bytes
            );
            let img = image::open(png).unwrap().into_rgb8();
            assert_eq!(img.get_pixel(0, 0).0, [234, 51, 35]);
            assert_eq!(img.get_pixel(15, 0).0, [117, 251, 76]);
        }
    }
}
