use pika_domain::*;
use pika_export::*;
use std::path::PathBuf;
fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../design-demos/assets/photo-{name}.jpg"))
}
fn source(name: &str) -> Source {
    Source {
        path: fixture(name),
        edit: EditState {
            rotation_deg: 90,
            crop: NormalizedRect {
                x: 0.125,
                y: 0.125,
                w: 0.75,
                h: 0.75,
            },
            ..Default::default()
        },
    }
}
fn pixels(path: &std::path::Path) -> u64 {
    image::open(path)
        .unwrap()
        .into_rgba8()
        .as_raw()
        .iter()
        .fold(0xcbf29ce484222325u64, |h, b| {
            (h ^ u64::from(*b)).wrapping_mul(0x100000001b3)
        })
}
#[test]
fn real_frames() {
    let dir = tempfile::tempdir().unwrap();
    let mut actual = vec![];
    for (i, kind) in [
        BorderType::Brand,
        BorderType::Polaroid,
        BorderType::Poster,
        BorderType::Solid,
        BorderType::None,
        BorderType::Film,
    ]
    .into_iter()
    .enumerate()
    {
        let src = source(["kyoto", "alpine", "arch"][i % 3]);
        let out = dir.path().join(format!("{i}.png"));
        let spec = BorderSpec {
            kind,
            caption: CaptionOptions {
                enabled: true,
                text: "LEICA M11  Summilux 35mm\n35mm  f/2  1/500s  ISO 160".into(),
            },
            watermark: WatermarkOptions {
                text: "PikaFolio".into(),
                opacity: 220,
                outside: i % 2 == 1,
            },
            color_rgba: if i == 5 { [16, 16, 16, 255] } else { [255; 4] },
            ..Default::default()
        };
        let plan = export_edited(
            &src.path,
            &out,
            &spec,
            &src.edit,
            &ExportOptions {
                format: ExportFormat::Png,
                ..Default::default()
            },
            &CancelToken::default(),
        )
        .unwrap();
        assert_eq!((plan.photo.w, plan.photo.h), (540, 720));
        assert_eq!(
            image::image_dimensions(&out).unwrap(),
            (plan.canvas_width, plan.canvas_height)
        );
        actual.push(pixels(&out));
    }
    assert_eq!(
        actual,
        vec![
            12087606177913309003,
            4958692842858978668,
            93755884162268766,
            2712303124727552076,
            8151483058187175031,
            1925936471324383237
        ]
    );
}
#[test]
fn real_collages() {
    let dir = tempfile::tempdir().unwrap();
    let inputs = ["kyoto", "alpine", "arch"].map(source);
    let mut actual = vec![];
    for (i, (layout, vertical)) in [
        (CollageLayout::Grid, false),
        (CollageLayout::Strip, false),
        (CollageLayout::Strip, true),
    ]
    .into_iter()
    .enumerate()
    {
        let spec = CollageSpec {
            layout,
            vertical,
            long_edge: 640,
            margin: 12,
            gap: 8,
            background: [31, 32, 33, 255],
            layers: vec![],
            aspects: vec![],
        };
        let path = dir.path().join(format!("{i}.png"));
        let p = render_collage_to_file(
            &inputs,
            &path,
            &spec,
            &ExportOptions {
                format: ExportFormat::Png,
                ..Default::default()
            },
            &CancelToken::default(),
        )
        .unwrap();
        let img = image::open(&path).unwrap().into_rgba8();
        assert_eq!(img.dimensions(), (p.width, p.height));
        assert_eq!(img.get_pixel(0, 0).0, spec.background);
        for cell in p.cells {
            assert_ne!(
                img.get_pixel(cell.x + cell.w / 2, cell.y + cell.h / 2).0,
                spec.background
            );
        }
        actual.push(pixels(&path));
        for n in [0, 1, 21] {
            assert!(pika_render::compute_collage_plan(n, &spec).is_err());
        }
        assert_eq!(
            pika_render::compute_collage_plan(20, &spec)
                .unwrap()
                .cells
                .len(),
            20
        );
    }
    assert_eq!(
        actual,
        vec![
            4176387410659080909,
            7147140413674030906,
            13049335893102945390
        ]
    );
}
#[test]
fn retry_and_cancel() {
    let dir = tempfile::tempdir().unwrap();
    let global = BorderSpec {
        kind: BorderType::Solid,
        ..Default::default()
    };
    let mut jobs: Vec<_> = ["kyoto", "bad", "kyoto"]
        .iter()
        .enumerate()
        .map(|(i, name)| BatchItem {
            id: i.to_string(),
            source: source(name),
            frame: (i == 2).then(BorderSpec::default),
        })
        .collect();
    let run = |items: &[BatchItem], prev: Option<&[BatchResult]>, cancel: &CancelToken| {
        export_batch(
            items,
            dir.path(),
            &global,
            &ExportOptions {
                target_long_edge: 420,
                ..Default::default()
            },
            cancel,
            prev,
        )
    };
    let token = CancelToken::default();
    let rows = run(&jobs, None, &token);
    assert!(rows[1].result.is_err());
    let a = rows[0].result.as_ref().unwrap();
    let b = rows[2].result.as_ref().unwrap();
    assert_ne!(a, b);
    assert_ne!(
        image::image_dimensions(a).unwrap(),
        image::image_dimensions(b).unwrap()
    );
    jobs[1].source = source("alpine");
    let retry = run(&jobs, Some(&rows), &token);
    assert_eq!(retry.len(), 1);
    assert_eq!(retry[0].id, "1");
    image::open(retry[0].result.as_ref().unwrap()).unwrap();
    token.cancel();
    assert!(run(&jobs, None, &token)
        .iter()
        .all(|r| matches!(r.result, Err(PikaError::Cancelled))));
    assert_eq!(dir.path().read_dir().unwrap().count(), 3);
}
