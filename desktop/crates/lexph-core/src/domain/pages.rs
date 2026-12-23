//! Pages of a document: a page range, one page's text, and the search inside a document
//! (docs/desktop/phases/phase-10-claude-subscription.md §4). Pure.

use std::collections::BTreeMap;

/// A 1-based inclusive page range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageRange {
    /// First page, 1-based.
    pub start_page: u32,
    /// Last page, inclusive.
    pub end_page: u32,
}

impl PageRange {
    /// Whether `page` lies in the range.
    #[must_use]
    pub fn contains(self, page: u32) -> bool {
        (self.start_page..=self.end_page).contains(&page)
    }
}

/// The text of one page, by its original page number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageText {
    /// Page number, 1-based.
    pub page: u32,
    /// Its text; blank when the page has none (a scan, for example).
    pub text: String,
}

/// BM25 term-frequency saturation.
const K1: f64 = 1.2;
/// BM25 length normalisation.
const B: f64 = 0.75;

fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// `usize` to `f64`; page and word counts are far below the 2^32 where this would saturate.
fn number(n: usize) -> f64 {
    f64::from(u32::try_from(n).unwrap_or(u32::MAX))
}

/// The pages that best match `query`, best first (ties: the earlier page), at most `limit`.
/// Pages that share no word with the query are left out.
#[must_use]
pub fn search_pages(pages: &[PageText], query: &str, limit: usize) -> Vec<PageText> {
    let mut terms = words(query);
    terms.sort_unstable();
    terms.dedup();
    let docs: Vec<BTreeMap<String, usize>> = pages
        .iter()
        .map(|p| {
            words(&p.text)
                .into_iter()
                .fold(BTreeMap::new(), |mut m, w| {
                    *m.entry(w).or_insert(0) += 1;
                    m
                })
        })
        .collect();
    let lengths: Vec<f64> = docs.iter().map(|d| number(d.values().sum())).collect();
    let average = (lengths.iter().sum::<f64>() / number(docs.len()).max(1.0)).max(1.0);
    let mut scores = vec![0.0; pages.len()];
    for term in &terms {
        let matching = number(docs.iter().filter(|d| d.contains_key(term)).count());
        let rarity = ((number(docs.len()) - matching + 0.5) / (matching + 0.5) + 1.0).ln();
        for ((score, doc), length) in scores.iter_mut().zip(&docs).zip(&lengths) {
            let tf = number(doc.get(term).copied().unwrap_or(0));
            *score += rarity * tf * (K1 + 1.0) / (tf + K1 * (1.0 - B + B * length / average));
        }
    }
    let mut ranked: Vec<(f64, &PageText)> = scores
        .into_iter()
        .zip(pages)
        .filter(|(s, _)| *s > 0.0)
        .collect();
    ranked.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.page.cmp(&b.1.page)));
    ranked
        .into_iter()
        .take(limit)
        .map(|(_, p)| p.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{PageText, search_pages};

    fn pages(texts: &[&str]) -> Vec<PageText> {
        (1u32..)
            .zip(texts)
            .map(|(page, t)| PageText {
                page,
                text: (*t).to_owned(),
            })
            .collect()
    }

    fn found(texts: &[&str], query: &str, limit: usize) -> Vec<u32> {
        let hits = search_pages(&pages(texts), query, limit);
        hits.iter().map(|p| p.page).collect()
    }

    #[test]
    fn ranks_the_page_with_the_rarer_words_first() {
        let texts = [
            "the court the court the court",
            "the lease was rescinded by the court",
            "the annex",
        ];

        assert_eq!(found(&texts, "Was the LEASE rescinded?", 2), [2, 1]);
    }

    #[test]
    fn leaves_out_pages_without_any_query_word_and_keeps_the_limit() {
        let texts = ["alpha beta", "", "alpha", "gamma"];

        assert_eq!(found(&texts, "alpha", 5).len(), 2);
        assert_eq!(found(&texts, "alpha", 1).len(), 1);
        assert_eq!(found(&texts, "delta", 5), Vec::<u32>::new());
        assert_eq!(found(&[], "alpha", 5), Vec::<u32>::new());
    }
}
