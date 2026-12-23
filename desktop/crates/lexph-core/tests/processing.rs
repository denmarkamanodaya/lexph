//! Document processing: read the page texts on this Mac, then ready (or failed).

// Test helpers outside #[test] fns: a failed setup must fail the test loudly.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use lexph_core::domain::pages::PageRange;
use lexph_core::error::ErrorCode;
use lexph_core::model::DocStatus;
use lexph_core::ports::{DocStore, FileStore, PageStore};
use lexph_core::usecases::processing::{docs_to_resume, process_doc};
use lexph_testkit::builders::doc;
use lexph_testkit::contract::assert_code;
use lexph_testkit::fakes::fake_pdf;
use lexph_testkit::world::World;

const D: &str = "00000000000000d1";

/// A confirmed doc in `processing` whose stored PDF is `pdf`.
fn confirmed(w: &World, pdf: &[u8]) {
    w.store.create_doc(&doc(D, DocStatus::Processing)).unwrap();
    w.files.write_partial(D, 0, pdf).unwrap();
    w.files.commit_partial(D).unwrap();
}

#[test]
fn reads_every_page_and_becomes_ready_without_parts() {
    let w = World::new();
    confirmed(&w, &fake_pdf(&["one", "", "three"]));

    let ready = process_doc(&w.processing(), D).unwrap();

    assert_eq!(
        (ready.status, ready.page_count, ready.parts.len()),
        (DocStatus::Ready, Some(3), 0)
    );
    assert_eq!(ready.processing_attempts, 1);
    assert_eq!(w.store.get_doc(D).unwrap().value, ready);
    let range = PageRange {
        start_page: 1,
        end_page: 3,
    };
    let pages = w.store.read_pages(D, range).unwrap();
    let texts: Vec<_> = pages.iter().map(|p| (p.page, p.text.as_str())).collect();
    assert_eq!(texts, [(1, "one"), (2, ""), (3, "three")]);
}

#[test]
fn an_unreadable_pdf_fails_the_doc_and_stores_no_pages() {
    let w = World::new();
    confirmed(&w, b"%PDF-1.7 not the fake format");

    assert_code(process_doc(&w.processing(), D), ErrorCode::UploadInvalid);

    assert_eq!(w.store.get_doc(D).unwrap().value.status, DocStatus::Failed);
    assert_eq!(w.store.page_total(D).unwrap(), 0);
}

#[test]
fn a_doc_that_is_not_processing_is_left_alone() {
    let w = World::new();
    let ready = w.add_doc(D, &["one"]);

    assert_eq!(process_doc(&w.processing(), D).unwrap(), ready);
}

#[test]
fn resumes_processing_docs_and_ready_docs_whose_text_was_never_read() {
    let w = World::new();
    let ids = [
        "00000000000000a1",
        "00000000000000a2",
        "00000000000000a3",
        "00000000000000a4",
    ];
    let old = lexph_core::model::Doc {
        processing_attempts: 2,
        ..doc(ids[1], DocStatus::Ready)
    };
    w.store
        .create_doc(&doc(ids[0], DocStatus::Processing))
        .unwrap();
    w.store.create_doc(&old).unwrap();
    w.add_doc(ids[2], &["read"]);
    w.store.create_doc(&doc(ids[3], DocStatus::Failed)).unwrap();

    let mut resumed = docs_to_resume(&w.store, &w.store).unwrap();

    resumed.sort_unstable();
    assert_eq!(resumed, [ids[0], ids[1]]);
    let moved = w.store.get_doc(ids[1]).unwrap().value;
    assert_eq!(
        (moved.status, moved.processing_attempts),
        (DocStatus::Processing, 0)
    );
}

/// A doc left in `processing` by a run that crashed the app, after `attempts` runs.
fn stuck(id: &str, attempts: u32) -> lexph_core::model::Doc {
    lexph_core::model::Doc {
        processing_attempts: attempts,
        ..doc(id, DocStatus::Processing)
    }
}

#[test]
fn a_stuck_doc_is_retried_once_then_marked_failed_instead_of_looping() {
    let w = World::new();
    let (once, twice) = ("00000000000000b1", "00000000000000b2");
    w.store.create_doc(&stuck(once, 1)).unwrap();
    w.store.create_doc(&stuck(twice, 2)).unwrap();

    let resumed = docs_to_resume(&w.store, &w.store).unwrap();

    assert_eq!(resumed, [once]);
    assert_eq!(
        w.store.get_doc(once).unwrap().value.status,
        DocStatus::Processing
    );
    assert_eq!(
        w.store.get_doc(twice).unwrap().value.status,
        DocStatus::Failed
    );
}

#[test]
fn every_run_counts_an_attempt_before_any_work() {
    let w = World::new();
    w.store.create_doc(&stuck(D, 1)).unwrap();
    w.files.write_partial(D, 0, b"not a fake pdf").unwrap();
    w.files.commit_partial(D).unwrap();

    assert_code(process_doc(&w.processing(), D), ErrorCode::UploadInvalid);

    assert_eq!(w.store.get_doc(D).unwrap().value.processing_attempts, 2);
}
