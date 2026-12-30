// Made by Nordan
use std::fs;
use std::path::Path;
use std::process::Command;

fn convert(input: &Path, target: &str) {
    let result = Command::new(env!("CARGO_BIN_EXE_file-converter"))
        .args(["--json", "--lang", "en", "--to", target, "--"])
        .arg(input)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{input:?} to {target}: {} {}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
}

fn picture(dir: &Path) -> std::path::PathBuf {
    let source = dir.join("shape.svg");
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="48" height="32"><rect x="4" y="6" width="20" height="16" fill="red"/></svg>"#;
    fs::write(&source, svg).unwrap();
    convert(&source, "png");
    assert_eq!(fs::read_to_string(source).unwrap(), svg);
    dir.join("shape.png")
}

#[test]
fn trace_produces_paths_and_preserves_the_original_canvas() {
    let dir = tempfile::tempdir().unwrap();
    let png = picture(dir.path());
    let before = fs::read(&png).unwrap();
    let source = fs::read(png.with_extension("svg")).unwrap();
    convert(&png, "svg");
    assert_eq!(fs::read(&png).unwrap(), before);
    assert_eq!(fs::read(png.with_extension("svg")).unwrap(), source);
    let traced = dir.path().join("shape (2).svg");
    let xml = fs::read_to_string(&traced).unwrap();
    assert!(xml.contains("<path") && !xml.contains("data:image"));
    convert(&traced, "png");
    let result = image::open(traced.with_extension("png"))
        .unwrap()
        .to_rgba8();
    assert_eq!(result.dimensions(), (48, 32));
    assert_eq!(result.get_pixel(10, 12).0, [255, 0, 0, 255]);
    assert_eq!(result.get_pixel(40, 20).0[3], 0);
}

#[test]
fn pdf_export_preserves_the_picture() {
    let dir = tempfile::tempdir().unwrap();
    let png = picture(dir.path());
    let before = fs::read(&png).unwrap();
    convert(&png, "pdf");
    let pdf = png.with_extension("pdf");
    assert!(fs::read(&pdf).unwrap().starts_with(b"%PDF-"));
    #[cfg(windows)]
    {
        convert(&pdf, "png");
        let output = dir.path().join("shape (2).png");
        let page = image::open(output).unwrap().to_rgb8();
        let center = page.get_pixel(page.width() / 4, page.height() / 2);
        assert!(center[0] > 200 && center[1] < 60 && center[2] < 60);
    }
    assert_eq!(fs::read(&png).unwrap(), before);
}
