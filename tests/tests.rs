use log::info;
use pdf_extract::{extract_text, HTMLOutput, OutputDev, PlainTextOutput, Transform};
use test_log::test;
// Shorthand for creating ExpectedText
// example: expected!("atomic.pdf", "Atomic Data");
macro_rules! expected {
    ($filename:expr, $text:expr) => {
        ExpectedText {
            filename: $filename,
            text: $text,
        }
    };
}

// Use the macro to create a list of ExpectedText
// and then check if the text is correctly extracted
#[test]
fn extract_expected_text() {
    let docs = vec![expected!("documents_stack.pdf.link", "mouse button until")];
    for doc in docs {
        doc.test();
    }
}

#[test]
// iterate over all docs in the `tests/docs` directory, don't crash
fn extract_all_docs() {
    let docs = std::fs::read_dir("tests/docs").unwrap();
    for doc in docs {
        let doc = doc.unwrap();
        let path = doc.path();
        let filename = path.file_name().unwrap().to_string_lossy();
        expected!(&filename, "").test();
    }
}

#[test]
fn html_font_size_follows_area_under_rotation_and_reflection() {
    let c = std::f64::consts::FRAC_1_SQRT_2;
    for (matrix, expected) in [
        (Transform::identity(), 12.0),
        (Transform::row_major(c, c, -c, c, 10., 20.), 12.0),
        (Transform::row_major(0., 1., -1., 0., 10., 20.), 12.0),
        (Transform::create_scale(1., -1.), 12.0),
        (Transform::create_scale(2., 2.), 24.0),
        (Transform::create_scale(1., 4.), 24.0),
    ] {
        let mut bytes = Vec::new();
        let mut output = HTMLOutput::new(&mut bytes);
        output.output_character(&matrix, 0.5, 0., 12., "A").unwrap();
        output.end_page().unwrap();

        let html = String::from_utf8(bytes).unwrap();
        let mut sizes = html.split("font-size: ").skip(1).peekable();
        assert!(sizes.peek().is_some(), "missing font size for {:?}", matrix);
        for value in sizes {
            let (px, _) = value.split_once("px").unwrap();
            let size: f64 = px.parse().unwrap();
            assert!(
                (size - expected).abs() < 1e-10,
                "expected {}px, got {}px for {:?}",
                expected,
                size,
                matrix
            );
        }
    }
}

#[test]
fn reflected_text_keeps_word_spacing() {
    let mut text = String::new();
    let mut output = PlainTextOutput::new(&mut text);
    for (x, word) in [(0., "A"), (24., "B")] {
        let matrix = Transform::row_major(1., 0., 0., -1., x, 0.);
        output.begin_word().unwrap();
        output.output_character(&matrix, 0.5, 0., 12., word).unwrap();
        output.end_word().unwrap();
    }
    assert_eq!(text, "A B");
}

// data structure to make it easy to check if certain files are correctly parsed
// e.g. ExpectedText { filename: "atomic.pdf", text: "Atomic Data" }
#[derive(Debug, PartialEq)]
struct ExpectedText<'a> {
    filename: &'a str,
    text: &'a str,
}

impl ExpectedText<'_> {
    /// Opens the `filename` from `tests/docs`, extracts the text and checks if it contains `text`
    /// If the file ends with `_link`, it will download the file from the url in the file to the `tests/docs_cache` directory
    fn test(self) {
        let ExpectedText { filename, text } = self;
        let file_path = if filename.ends_with(".pdf.link") {
            let docs_cache = "tests/docs_cache";
            if !std::path::Path::new(docs_cache).exists() {
                // This might race with exists test above, but that's fine
                if let Err(e) = std::fs::create_dir(docs_cache) {
                    if e.kind() != std::io::ErrorKind::AlreadyExists {
                        panic!("Failed to create directory {}, {}", docs_cache, e);
                    }
                } 
            }
            let file_path = format!("{}/{}", docs_cache, filename.replace(".link", ""));
            if std::path::Path::new(&file_path).exists() {
                file_path
            } else {
                let url = std::fs::read_to_string(format!("tests/docs/{}", filename)).unwrap();
                let resp = ureq::get(&url).call().unwrap();
                let mut file = std::fs::File::create(&file_path).unwrap();
                std::io::copy(&mut resp.into_reader(), &mut file).unwrap();
                file_path
            }
        } else {
            format!("tests/docs/{}", filename)
        };
        let out = extract_text(file_path)
            .unwrap_or_else(|e| panic!("Failed to extract text from {}, {}", filename, e));
        info!("{}", out);
        assert!(
            out.contains(text),
            "Text {} does not contain '{}'",
            filename,
            text
        );
    }
}
