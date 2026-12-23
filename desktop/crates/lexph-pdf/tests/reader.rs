//! `LopdfTextReader` keeps the `PdfTextReader` contract on real PDFs made with lopdf.

// Test helpers outside #[test] fns: a failed setup must fail the test loudly.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use lexph_core::error::ErrorCode;
use lexph_core::ports::PdfTextReader;
use lexph_pdf::LopdfTextReader;
use lexph_testkit::contract::{assert_code, pdf_text_reader_contract};
use lexph_testkit::pdf::{make_pdf, make_pdf_with_text};

#[test]
fn lopdf_keeps_the_pdf_text_reader_contract() {
    pdf_text_reader_contract(&LopdfTextReader, |texts| {
        let pages = u32::try_from(texts.len()).unwrap();
        make_pdf_with_text(pages, |_| 0, |p| texts[p as usize - 1].clone())
    });
}

#[test]
fn reads_every_page_of_a_long_pdf_in_order() {
    let texts = LopdfTextReader.page_texts(&make_pdf(250, |_| 0)).unwrap();

    assert_eq!(texts.len(), 250);
    assert_eq!(texts[0].trim(), "PAGE 1");
    assert_eq!(texts[249].trim(), "PAGE 250");
}

#[test]
fn refuses_bytes_that_are_not_a_pdf() {
    assert_code(
        LopdfTextReader.page_texts(b"%PDF-1.7 truncated"),
        ErrorCode::UploadInvalid,
    );
}
