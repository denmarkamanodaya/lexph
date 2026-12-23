//! Get config, get usage and the daily question limit.

// Test helpers outside #[test] fns: a failed setup must fail the test loudly.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use lexph_core::error::ErrorCode;
use lexph_core::model::Usage;
use lexph_core::ports::{SettingsStore, UsageMeter};
use lexph_core::usecases::settings::{
    ConfigSource, ModelOption, daily_question_cap, get_config, get_usage, update_daily_question_cap,
};
use lexph_testkit::contract::assert_code;
use lexph_testkit::fakes::MemoryStore;
use lexph_testkit::world::World;

#[test]
fn shows_the_first_model_as_default_and_labels_each_id() {
    let source = ConfigSource {
        model_ids: &["claude-sonnet-5-5", "custom-model"],
        labels: &[("claude-sonnet-5-5", "Sonnet 5.5")],
        max_attached_docs: 5,
        daily_question_cap: 100,
    };

    let config = get_config(&source);

    assert_eq!(config.model, "claude-sonnet-5-5");
    assert_eq!(
        config.models,
        [
            ModelOption {
                id: "claude-sonnet-5-5".into(),
                label: "Sonnet 5.5".into()
            },
            ModelOption {
                id: "custom-model".into(),
                label: "custom-model".into()
            },
        ]
    );
    assert_eq!(
        (config.max_attached_docs, config.daily_question_cap),
        (5, 100)
    );
}

#[test]
fn reads_today_by_the_utc_day_of_the_clock() {
    let w = World::new();
    let call = Usage {
        input: 1,
        output: 2,
        cache_read: 3,
        cache_write: 4,
    };
    w.store.add_tokens("2026-11-11", &call).unwrap();
    w.store.add_tokens("2026-11-12", &call).unwrap();

    let report = get_usage(&w.store, &w.clock).unwrap();

    assert_eq!(report.today, call);
    assert_eq!(report.total.input, 2);
}

#[test]
fn uses_the_default_daily_limit_until_the_user_sets_one() {
    let settings = MemoryStore::new();

    assert_eq!(daily_question_cap(&settings, 100).unwrap(), 100);
    update_daily_question_cap(&settings, 25).unwrap();

    assert_eq!(daily_question_cap(&settings, 100).unwrap(), 25);
}

#[test]
fn accepts_daily_limits_from_one_to_ten_thousand_only() {
    let settings = MemoryStore::new();

    assert_code(
        update_daily_question_cap(&settings, 0),
        ErrorCode::ValidationFailed,
    );
    assert_code(
        update_daily_question_cap(&settings, 10_001),
        ErrorCode::ValidationFailed,
    );
    assert_eq!(update_daily_question_cap(&settings, 1).unwrap(), 1);
    assert_eq!(
        update_daily_question_cap(&settings, 10_000).unwrap(),
        10_000
    );
    assert_eq!(settings.daily_question_cap().unwrap(), Some(10_000));
}
