use super::{fingerprint_prefix, prefire_lead_percent};
use xai_grok_sampling_types::ConversationItem;

#[test]
fn fingerprint_stable_for_same_prefix() {
    let items = vec![
        ConversationItem::system("sys"),
        ConversationItem::user("hello"),
        ConversationItem::assistant("hi"),
    ];
    assert_eq!(fingerprint_prefix(&items), fingerprint_prefix(&items));
}

#[test]
fn fingerprint_changes_when_prefix_content_changes() {
    let base = vec![
        ConversationItem::system("sys"),
        ConversationItem::user("hello"),
    ];
    let edited = vec![
        ConversationItem::system("sys"),
        ConversationItem::user("HELLO there"), // The changed text stands in for a real edit or rewind of the prefix
    ];
    assert_ne!(
        fingerprint_prefix(&base),
        fingerprint_prefix(&edited),
        "a changed prefix must invalidate the cached NOTE1 fingerprint"
    );
}

#[test]
fn fingerprint_changes_when_opaque_payload_changes() {
    use xai_grok_sampling_types::ApiBackend;
    let base = vec![ConversationItem::OpaqueOutputItem {
        backend: ApiBackend::Responses,
        item: serde_json::json!({"type": "future_output_item", "id": "a"}),
    }];
    let edited = vec![ConversationItem::OpaqueOutputItem {
        backend: ApiBackend::Responses,
        item: serde_json::json!({"type": "future_output_item", "id": "b"}),
    }];
    let other_backend = vec![ConversationItem::OpaqueOutputItem {
        backend: ApiBackend::Messages,
        item: serde_json::json!({"type": "future_output_item", "id": "a"}),
    }];
    assert_ne!(
        fingerprint_prefix(&base),
        fingerprint_prefix(&edited),
        "a changed opaque payload must invalidate the cached NOTE1 fingerprint"
    );
    assert_ne!(
        fingerprint_prefix(&base),
        fingerprint_prefix(&other_backend),
        "the producing backend is part of the replayed prefix"
    );
}

#[test]
fn fingerprint_changes_with_length() {
    let short = vec![ConversationItem::user("a")];
    let long = vec![
        ConversationItem::user("a"),
        ConversationItem::assistant("b"),
    ];
    assert_ne!(fingerprint_prefix(&short), fingerprint_prefix(&long));
}

#[test]
fn prefire_lead_percent_defaults_to_10() {
    // SAFETY: single-threaded test mutation of our own env var.
    unsafe { std::env::remove_var("OPEN_BUILD_PREFIRE_LEAD_PERCENT") };
    assert_eq!(prefire_lead_percent(), 10);
}
