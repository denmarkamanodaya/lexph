//! Reads one MCP tool call into core's `ToolInput`. Only the value types are checked here (the
//! JSON is the vendor shape); the bounds are core's rule (`domain::tools::validate`).

use lexph_contracts::model_config::{
    ARTICLE_TOOL_NAME, CASE_SEARCH_TOOL_NAME, CASE_TOOL_NAME, DOC_READ_TOOL_NAME,
    DOC_SEARCH_TOOL_NAME, SEARCH_TOOL_NAME,
};
use lexph_core::domain::model_request::{
    RawArticleInput, RawCaseSearchInput, RawDocSearchInput, RawGetCaseInput, RawReadPagesInput,
    RawSearchInput, ToolInput,
};
use serde_json::{Map, Value};

/// A wrong value type or an unknown key.
struct Malformed;

/// What a tool's arguments read as.
type Read = Result<ToolInput, Malformed>;

/// The arguments of a call.
struct Args<'a>(&'a Map<String, Value>);

impl<'a> Args<'a> {
    /// The arguments, when every key is one of `keys`.
    fn only(args: &'a Value, keys: &[&str]) -> Result<Self, Malformed> {
        let args = args.as_object().ok_or(Malformed)?;
        let known = args.keys().all(|k| keys.contains(&k.as_str()));
        known.then_some(Self(args)).ok_or(Malformed)
    }

    /// An optional field read with `read`, which gives `None` for another type.
    fn field<T>(
        &self,
        key: &str,
        read: impl Fn(&Value) -> Option<T>,
    ) -> Result<Option<T>, Malformed> {
        match self.0.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(value) => read(value).map(Some).ok_or(Malformed),
        }
    }

    fn text(&self, key: &str) -> Result<Option<String>, Malformed> {
        self.field(key, |v| v.as_str().map(str::to_owned))
    }

    fn int(&self, key: &str) -> Result<Option<i64>, Malformed> {
        self.field(key, Value::as_i64)
    }

    /// The optional year range that both index searches take.
    fn years(&self) -> Result<(Option<i64>, Option<i64>), Malformed> {
        Ok((self.int("year_from")?, self.int("year_to")?))
    }
}

fn search_laws(args: &Value) -> Read {
    let keys = ["query", "law_number", "year_from", "year_to", "limit"];
    let args = Args::only(args, &keys)?;
    let (year_from, year_to) = args.years()?;
    Ok(ToolInput::SearchLaws(RawSearchInput {
        query: args.text("query")?,
        law_number: args.text("law_number")?,
        year_from,
        year_to,
        limit: args.int("limit")?,
    }))
}

fn get_article(args: &Value) -> Read {
    let args = Args::only(args, &["law_number", "article"])?;
    Ok(ToolInput::GetLawArticle(RawArticleInput {
        law_number: args.text("law_number")?,
        article: args.text("article")?,
    }))
}

fn search_cases(args: &Value) -> Read {
    let args = Args::only(args, &["query", "year_from", "year_to", "limit"])?;
    let (year_from, year_to) = args.years()?;
    Ok(ToolInput::SearchCases(RawCaseSearchInput {
        query: args.text("query")?,
        year_from,
        year_to,
        limit: args.int("limit")?,
    }))
}

fn get_case(args: &Value) -> Read {
    let args = Args::only(args, &["case", "focus"])?;
    Ok(ToolInput::GetCase(RawGetCaseInput {
        case: args.text("case")?,
        focus: args.text("focus")?,
    }))
}

fn search_document(args: &Value) -> Read {
    let args = Args::only(args, &["document", "query", "limit"])?;
    Ok(ToolInput::SearchDocument(RawDocSearchInput {
        document: args.text("document")?,
        query: args.text("query")?,
        limit: args.int("limit")?,
    }))
}

fn read_pages(args: &Value) -> Read {
    let args = Args::only(args, &["document", "from_page", "to_page"])?;
    Ok(ToolInput::ReadPages(RawReadPagesInput {
        document: args.text("document")?,
        from_page: args.int("from_page")?,
        to_page: args.int("to_page")?,
    }))
}

/// The input of a call to the tool `name` with `args`.
pub(crate) fn tool_input(name: &str, args: &Value) -> ToolInput {
    let read = match name {
        SEARCH_TOOL_NAME => search_laws(args),
        ARTICLE_TOOL_NAME => get_article(args),
        CASE_SEARCH_TOOL_NAME => search_cases(args),
        CASE_TOOL_NAME => get_case(args),
        DOC_SEARCH_TOOL_NAME => search_document(args),
        DOC_READ_TOOL_NAME => read_pages(args),
        _ => return ToolInput::Unknown(name.to_owned()),
    };
    read.unwrap_or_else(|_| ToolInput::Malformed(name.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::tool_input;
    use lexph_core::domain::model_request::{RawReadPagesInput, RawSearchInput, ToolInput};
    use serde_json::json;

    #[test]
    fn reads_the_arguments_of_a_known_tool() {
        let search = tool_input(
            "search_ph_laws",
            &json!({ "query": "bws", "law_number": "RA 9262", "limit": null }),
        );
        let read = tool_input(
            "read_document_pages",
            &json!({ "document": "D1", "from_page": 2 }),
        );

        assert_eq!(
            search,
            ToolInput::SearchLaws(RawSearchInput {
                query: Some("bws".into()),
                law_number: Some("RA 9262".into()),
                ..RawSearchInput::default()
            })
        );
        assert_eq!(
            read,
            ToolInput::ReadPages(RawReadPagesInput {
                document: Some("D1".into()),
                from_page: Some(2),
                to_page: None
            })
        );
    }

    #[test]
    fn flags_wrong_types_extra_keys_and_unknown_tools() {
        let malformed = [
            ("search_ph_laws", json!({ "query": 5 })),
            ("search_ph_cases", json!({ "limit": "3" })),
            ("get_law_article", json!({ "article": "1", "x": 1 })),
            ("get_case", json!([])),
            ("search_document", json!({ "path": "/etc/passwd" })),
            ("read_document_pages", json!({ "from_page": 1.5 })),
        ];
        for (name, args) in malformed {
            assert_eq!(tool_input(name, &args), ToolInput::Malformed(name.into()));
        }
        assert_eq!(
            tool_input("web_search", &json!({})),
            ToolInput::Unknown("web_search".into())
        );
    }
}
