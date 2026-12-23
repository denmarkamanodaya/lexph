//! `SettingsStore` contract (Phase 8).

use lexph_core::ports::SettingsStore;

/// Runs every `SettingsStore` promise against fresh stores from `make`.
pub fn settings_store_contract<S: SettingsStore>(make: impl Fn() -> S) {
    reads_no_cap_when_never_set(&make());
    reads_back_the_latest_cap(&make());
}

fn reads_no_cap_when_never_set(store: &impl SettingsStore) {
    assert_eq!(store.daily_question_cap().unwrap(), None);
}

fn reads_back_the_latest_cap(store: &impl SettingsStore) {
    store.set_daily_question_cap(250).unwrap();
    store.set_daily_question_cap(40).unwrap();

    assert_eq!(store.daily_question_cap().unwrap(), Some(40));
}
