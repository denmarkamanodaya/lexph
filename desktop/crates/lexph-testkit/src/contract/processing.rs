//! `PdfTextReader` and `PageStore` contracts.

use super::assert_code;
use crate::builders::doc;
use lexph_core::domain::pages::PageRange;
use lexph_core::error::ErrorCode;
use lexph_core::model::DocStatus;
use lexph_core::ports::{DocStore, PageStore, PdfTextReader};

/// Runs every `PdfTextReader` promise. `make_pdf(texts)` returns a PDF whose pages show `texts`.
///
/// # Panics
/// On the first broken promise.
pub fn pdf_text_reader_contract(
    reader: &impl PdfTextReader,
    make_pdf: impl Fn(&[String]) -> Vec<u8>,
) {
    let texts = ["The accused".to_owned(), String::new(), "Page 3".to_owned()];

    let read = reader.page_texts(&make_pdf(&texts)).unwrap();

    let read: Vec<&str> = read.iter().map(|t| t.trim()).collect();
    assert_eq!(read, texts, "every page, in order, blank ones included");
    assert_code(reader.page_texts(b"hello"), ErrorCode::UploadInvalid);
}

fn texts_of(
    store: &impl PageStore,
    id: &str,
    start_page: u32,
    end_page: u32,
) -> Vec<(u32, String)> {
    let range = PageRange {
        start_page,
        end_page,
    };
    let pages = store.read_pages(id, range).unwrap();
    pages.into_iter().map(|p| (p.page, p.text)).collect()
}

/// Runs every `PageStore` promise against fresh stores from `make`.
pub fn page_store_contract<S: PageStore + DocStore>(make: impl Fn() -> S) {
    reads_a_range_and_replaces_everything(&make());
    removing_the_doc_removes_its_pages(&make());
}

const A: &str = "0000000000000001";
const B: &str = "0000000000000002";

fn reads_a_range_and_replaces_everything(store: &(impl PageStore + DocStore)) {
    for id in [A, B] {
        store.create_doc(&doc(id, DocStatus::Ready)).unwrap();
    }
    let three = ["one".to_owned(), String::new(), "three".to_owned()];
    store.replace_pages(A, &three).unwrap();

    assert_eq!(
        (store.page_total(A).unwrap(), store.page_total(B).unwrap()),
        (3, 0)
    );
    assert_eq!(
        texts_of(store, A, 2, 9),
        [(2, String::new()), (3, "three".to_owned())]
    );
    store.replace_pages(A, &["new".to_owned()]).unwrap();
    assert_eq!(texts_of(store, A, 1, 9), [(1, "new".to_owned())]);
    assert_code(
        store.replace_pages("00000000000000ff", &three),
        ErrorCode::Internal,
    );
}

fn removing_the_doc_removes_its_pages(store: &(impl PageStore + DocStore)) {
    store.create_doc(&doc(A, DocStatus::Ready)).unwrap();
    store.replace_pages(A, &["one".to_owned()]).unwrap();

    store.remove_doc(A).unwrap();

    assert_eq!(store.page_total(A).unwrap(), 0);
}
