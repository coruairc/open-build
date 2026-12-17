use super::test_support::*;
use super::*;

fn messages_test_request(reasoning_effort: Option<crate::ReasoningEffort>) -> ConversationRequest {
    ConversationRequest {
        items: vec![ConversationItem::user("Hello")],
        model: Some("test-model".to_string()),
        reasoning_effort,
        ..Default::default()
    }
}

fn thinking_blocks(json: &serde_json::Value) -> Vec<&serde_json::Value> {
    json.get("messages")
        .and_then(|m| m.as_array())
        .into_iter()
        .flatten()
        .filter_map(|message| message.get("content").and_then(|c| c.as_array()))
        .flatten()
        .filter(|block| block.get("type").and_then(|t| t.as_str()) == Some("thinking"))
        .collect()
}

#[test]
fn json_schema_and_reasoning_effort_are_orthogonal_in_output_config() {
    let schema = serde_json::json!({
        "type": "object",
        "properties": { "x": { "type": "string" } },
        "required": ["x"]
    });
    let mut req = ConversationRequest::from_items(vec![ConversationItem::user("go")])
        .with_json_schema(schema);
    req.reasoning_effort = Some(crate::ReasoningEffort::High);

    let msgs = build_messages_request(&req);
    let oc = msgs.output_config.expect("output_config present");
    assert_eq!(oc.effort.as_deref(), Some("high"));
    assert!(oc.format.is_some());
    assert!(
        msgs.thinking.is_some(),
        "thinking set when effort is present"
    );
}

#[test]
fn test_messages_request_wire_format_for_supported_variants() {
    for (variant, expected) in [
        (crate::ReasoningEffort::Low, "low"),
        (crate::ReasoningEffort::Medium, "medium"),
        (crate::ReasoningEffort::High, "high"),
        (crate::ReasoningEffort::Xhigh, "xhigh"),
        (crate::ReasoningEffort::Max, "max"),
    ] {
        let req = messages_test_request(Some(variant));
        let msgs = build_messages_request(&req);
        let json = serde_json::to_value(&msgs).unwrap();
        assert_eq!(
            json.pointer("/output_config/effort")
                .and_then(|v| v.as_str()),
            Some(expected),
            "{variant:?} should map to output_config.effort={expected:?}; got: {json:#}",
        );
        assert_eq!(
            json.pointer("/thinking/type").and_then(|v| v.as_str()),
            Some("adaptive"),
            "{variant:?} should auto-pair thinking.type=adaptive; got: {json:#}",
        );
    }
}

#[test]
fn test_messages_request_omits_output_config_when_no_supported_effort() {
    let none_or_unsupported = [
        None,
        Some(crate::ReasoningEffort::None),
        Some(crate::ReasoningEffort::Minimal),
    ];
    for input in none_or_unsupported {
        let req = messages_test_request(input);
        let msgs = build_messages_request(&req);
        assert!(
            msgs.output_config.is_none(),
            "input {input:?} must not produce output_config",
        );
        assert!(
            msgs.thinking.is_none(),
            "input {input:?} must not auto-pair thinking",
        );
    }
}

#[test]
fn test_messages_request_thinking_carries_summarized_display() {
    let req = ConversationRequest {
        reasoning_effort: Some(crate::ReasoningEffort::High),
        ..ConversationRequest::from_items(vec![ConversationItem::user("hi")])
            .with_model("messages-compatible-model")
    };
    let msg = build_messages_request(&req);
    let json = serde_json::to_value(&msg).unwrap();
    assert_eq!(
        json.pointer("/thinking/type").and_then(|v| v.as_str()),
        Some("adaptive"),
        "thinking.type should be 'adaptive'; got: {json:#}",
    );
    assert_eq!(
        json.pointer("/thinking/display").and_then(|v| v.as_str()),
        Some("summarized"),
        "thinking.display must be 'summarized' so 4.7+ surfaces thinking content; got: {json:#}",
    );
}

#[test]
fn test_messages_request_omits_thinking_when_effort_unset() {
    let req = ConversationRequest::from_items(vec![ConversationItem::user("hi")])
        .with_model("messages-compatible-model");
    let msg = build_messages_request(&req);
    let json = serde_json::to_value(&msg).unwrap();
    assert!(
        json.get("thinking").is_none()
            || json
                .pointer("/thinking")
                .map(|v| v.is_null())
                .unwrap_or(false),
        "thinking must be absent when reasoning_effort is unset; got: {json:#}",
    );
    assert!(
        json.get("output_config").is_none()
            || json
                .pointer("/output_config")
                .map(|v| v.is_null())
                .unwrap_or(false),
        "output_config must be absent when reasoning_effort is unset; got: {json:#}",
    );
}

#[test]
fn test_messages_request_previous_tip_skips_a_trailing_user_run() {
    let mut items = vec![
        ConversationItem::system("You are a helpful assistant."),
        ConversationItem::user("Fix the bug"),
    ];
    items.extend(agent_turn(0));
    items.extend(agent_turn(1));
    // The shape after a parallel batch: tool results, then followups.
    items.push(ConversationItem::user("[Image content]"));
    items.push(ConversationItem::user("<system-reminder>"));

    let json = serde_json::to_value(build_messages_request(
        &ConversationRequest::from_items(items).with_model("messages-compatible-model"),
    ))
    .unwrap();
    let Some(messages) = json.get("messages").and_then(|v| v.as_array()) else {
        panic!("expected messages array: {json:#}");
    };

    let marked: Vec<usize> = messages
        .iter()
        .enumerate()
        .filter(|(_, m)| marker_on_last_block(m).is_some())
        .map(|(i, _)| i)
        .collect();
    let last_assistant = messages
        .iter()
        .rposition(|m| m.get("role").and_then(|r| r.as_str()) == Some("assistant"))
        .unwrap();
    let [prev_tip, tip] = marked.as_slice() else {
        panic!("tip and previous tip only: {json:#}");
    };
    assert_eq!(*tip, messages.len() - 1, "tip: {json:#}");
    assert!(
        *prev_tip < last_assistant,
        "the previous tip must sit before the last assistant turn, not inside \
             the trailing user run; got {marked:?} in {json:#}",
    );
}

#[test]
fn test_messages_request_cache_breakpoint_marks_an_image_tip() {
    let req = ConversationRequest::from_items(vec![
        ConversationItem::system("You are a helpful assistant."),
        ConversationItem::User(UserItem {
            content: vec![
                ContentPart::Text {
                    text: "what is in this screenshot".into(),
                },
                ContentPart::Image {
                    url: "data:image/png;base64,iVBOR".into(),
                },
            ],
            ..Default::default()
        }),
    ])
    .with_model("messages-compatible-model");

    let json = serde_json::to_value(build_messages_request(&req)).unwrap();
    let Some(first_msg) = json
        .get("messages")
        .and_then(|v| v.as_array())
        .and_then(|m| m.first())
    else {
        panic!("expected first message: {json:#}");
    };
    let Some(blocks) = first_msg.get("content").and_then(|c| c.as_array()) else {
        panic!("expected content array: {json:#}");
    };

    assert_eq!(
        blocks
            .last()
            .and_then(|b| b.get("type"))
            .and_then(|t| t.as_str()),
        Some("image")
    );
    assert_eq!(
        marker_on_last_block(first_msg),
        Some("ephemeral"),
        "{json:#}",
    );
    assert!(
        blocks
            .first()
            .is_some_and(|b| b.get("cache_control").is_none()),
        "{json:#}"
    );
}

#[test]
fn test_messages_request_cache_breakpoint_skips_thinking() {
    let mut req = ConversationRequest::from_items(vec![
        ConversationItem::user("Fix the bug"),
        // A replayable thinking block needs the thinking config and a signature.
        reasoning_sibling("", "weighing options", Some("sig-abc")),
        ConversationItem::assistant("Fixed it."),
    ])
    .with_model("messages-compatible-model");
    req.reasoning_effort = Some(crate::ReasoningEffort::High);

    let json = serde_json::to_value(build_messages_request(&req)).unwrap();
    let Some(asst) = json
        .get("messages")
        .and_then(|v| v.as_array())
        .and_then(|m| m.get(1))
    else {
        panic!("expected assistant message: {json:#}");
    };
    let Some(blocks) = asst.get("content").and_then(|c| c.as_array()) else {
        panic!("expected content array: {json:#}");
    };

    let thinking = blocks
        .iter()
        .find(|b| b.get("type").and_then(|t| t.as_str()) == Some("thinking"))
        .expect("reasoning should emit a thinking block");
    assert!(thinking.get("cache_control").is_none(), "{json:#}");
    assert_eq!(marker_on_last_block(asst), Some("ephemeral"), "{json:#}",);
}

/// Reasoning replayed without a top-level thinking config is rejected by the
/// Messages API, so the main converter strips it exactly like the side-call predicate.
#[test]
fn reasoning_stripped_without_thinking_config() {
    for effort in [
        None,
        Some(crate::ReasoningEffort::None),
        Some(crate::ReasoningEffort::Minimal),
    ] {
        let req = ConversationRequest {
            items: vec![
                ConversationItem::user("Fix the bug"),
                reasoning_sibling("", "weighing options", Some("sig-abc")),
                ConversationItem::assistant("Fixed it."),
            ],
            model: Some("messages-compatible-model".to_string()),
            reasoning_effort: effort,
            ..Default::default()
        };
        let json = serde_json::to_value(build_messages_request(&req)).unwrap();
        assert!(
            thinking_blocks(&json).is_empty(),
            "effort {effort:?} has no thinking config, so no thinking block may be replayed: {json:#}"
        );
    }
}

/// A redacted thinking blob must be echoed as `redacted_thinking`, not dropped for
/// lack of a signature and not rewritten as a signed thinking block.
#[test]
fn redacted_thinking_replays_without_a_signature() {
    let req = ConversationRequest {
        items: vec![
            ConversationItem::user("Fix the bug"),
            ConversationItem::Reasoning(crate::rs::ReasoningItem {
                id: REDACTED_THINKING_ITEM_ID.to_owned(),
                summary: vec![],
                content: None,
                encrypted_content: Some("EvwBCkgY...opaque".to_owned()),
                status: None,
            }),
            ConversationItem::assistant("I can't share that."),
        ],
        model: Some("messages-compatible-model".to_string()),
        reasoning_effort: Some(crate::ReasoningEffort::High),
        ..Default::default()
    };
    let json = serde_json::to_value(build_messages_request(&req)).unwrap();
    let blocks: Vec<&serde_json::Value> = json
        .get("messages")
        .and_then(|m| m.as_array())
        .into_iter()
        .flatten()
        .filter_map(|message| message.get("content").and_then(|c| c.as_array()))
        .flatten()
        .filter(|block| block.get("type").and_then(|t| t.as_str()) == Some("redacted_thinking"))
        .collect();
    let redacted = blocks
        .first()
        .copied()
        .expect("redacted thinking must be replayed");
    assert_eq!(blocks.len(), 1, "{json:#}");
    assert_eq!(
        redacted.get("data").and_then(|v| v.as_str()),
        Some("EvwBCkgY...opaque"),
        "{json:#}"
    );
    assert!(
        thinking_blocks(&json).is_empty(),
        "a redaction is not a signed thinking block: {json:#}"
    );
}

/// With thinking active, a Messages-shaped reasoning item replays as a signed
/// thinking block carrying its text and encrypted signature.
#[test]
fn reasoning_replays_as_thinking_with_signature() {
    let req = ConversationRequest {
        items: vec![
            ConversationItem::user("Fix the bug"),
            reasoning_sibling("", "weighing options", Some("sig-abc")),
            ConversationItem::assistant("Fixed it."),
        ],
        model: Some("messages-compatible-model".to_string()),
        reasoning_effort: Some(crate::ReasoningEffort::High),
        ..Default::default()
    };
    let json = serde_json::to_value(build_messages_request(&req)).unwrap();
    let blocks = thinking_blocks(&json);
    let [thinking] = blocks.as_slice() else {
        panic!("expected exactly one thinking block: {json:#}");
    };
    assert_eq!(
        thinking.get("thinking").and_then(|v| v.as_str()),
        Some("weighing options"),
        "{json:#}"
    );
    assert_eq!(
        thinking.get("signature").and_then(|v| v.as_str()),
        Some("sig-abc"),
        "{json:#}"
    );
}

/// Reasoning produced by another backend must not cross over when the session
/// switches backends: its non-empty wire id marks a Responses item, and its opaque
/// blob is not a Messages thinking signature.
#[test]
fn foreign_backend_reasoning_dropped_on_messages() {
    let req = ConversationRequest {
        items: vec![
            ConversationItem::user("Fix the bug"),
            reasoning_sibling("rs_resp_123", "responses summary", Some("tco_opaque_blob")),
            ConversationItem::assistant("Fixed it."),
        ],
        model: Some("messages-compatible-model".to_string()),
        reasoning_effort: Some(crate::ReasoningEffort::High),
        ..Default::default()
    };
    let json = serde_json::to_value(build_messages_request(&req)).unwrap();
    assert!(
        thinking_blocks(&json).is_empty(),
        "a Responses reasoning item must not become a Messages thinking block: {json:#}"
    );
}

/// Chat reasoning carries no signature; it cannot be replayed as a thinking block
/// even while thinking is active.
#[test]
fn unsigned_reasoning_dropped_on_messages() {
    let req = ConversationRequest {
        items: vec![
            ConversationItem::user("Fix the bug"),
            reasoning_sibling("", "plain text reasoning", None),
            ConversationItem::assistant("Fixed it."),
        ],
        model: Some("messages-compatible-model".to_string()),
        reasoning_effort: Some(crate::ReasoningEffort::High),
        ..Default::default()
    };
    let json = serde_json::to_value(build_messages_request(&req)).unwrap();
    assert!(
        thinking_blocks(&json).is_empty(),
        "unsigned reasoning must not be replayed as a thinking block: {json:#}"
    );
}

/// A dropped reasoning sibling emits nothing, so it must not change how the
/// surrounding tool result and assistant messages are grouped. This pins the
/// converter's ordering invariant: pending tool results are flushed by the next
/// item that emits, whether or not the dropped item flushes first.
#[test]
fn dropped_reasoning_does_not_change_message_grouping() {
    let items_without = vec![
        ConversationItem::user("Fix the bug"),
        ConversationItem::assistant_tool_calls(vec![ToolCall {
            id: "call_1".into(),
            name: "read_file".to_string(),
            arguments: "{}".into(),
        }]),
        ConversationItem::tool_result("call_1", "file contents"),
        ConversationItem::assistant("Fixed it."),
    ];
    let mut items_with = items_without.clone();
    items_with.insert(
        3,
        reasoning_sibling("rs_resp_123", "foreign summary", Some("tco_opaque_blob")),
    );

    let request = |items| ConversationRequest {
        items,
        model: Some("messages-compatible-model".to_string()),
        reasoning_effort: Some(crate::ReasoningEffort::High),
        ..Default::default()
    };
    let without = serde_json::to_value(build_messages_request(&request(items_without))).unwrap();
    let with = serde_json::to_value(build_messages_request(&request(items_with))).unwrap();
    assert_eq!(
        without.get("messages"),
        with.get("messages"),
        "a dropped Reasoning item must not change message grouping: with={with:#}, without={without:#}"
    );
}

#[test]
fn test_btw_cross_api_messages_no_regressions() {
    let items = btw_prepare_items(btw_mid_turn_conversation());
    let req = ConversationRequest::from_items(items);
    let msg = build_messages_request(&req);
    let json = serde_json::to_value(&msg).unwrap();

    let messages = json.get("messages").unwrap().as_array().unwrap();

    // No thinking blocks anywhere.
    for (i, m) in messages.iter().enumerate() {
        if let Some(content) = m.get("content").and_then(|c| c.as_array()) {
            for block in content {
                assert_ne!(
                    block.get("type").and_then(|t| t.as_str()),
                    Some("thinking"),
                    "messages[{i}] must not contain thinking blocks",
                );
            }
        }
    }

    // Last assistant message must not have unanswered tool_use.
    let last_assistant = messages
        .iter()
        .rev()
        .find(|m| m.get("role").and_then(|r| r.as_str()) == Some("assistant"))
        .expect("should have an assistant message");
    if let Some(content) = last_assistant.get("content").and_then(|c| c.as_array()) {
        for block in content {
            assert_ne!(
                block.get("type").and_then(|t| t.as_str()),
                Some("tool_use"),
                "last assistant in btw request must not have unanswered tool_use",
            );
        }
    }

    // Top-level thinking must be absent (no reasoning_effort set).
    assert!(
        json.get("thinking").is_none() || json.pointer("/thinking").is_some_and(|v| v.is_null()),
        "top-level thinking must be absent; got: {json:#}",
    );

    assert!(
        json.get("temperature").is_none()
            || json.pointer("/temperature").is_some_and(|v| v.is_null()),
        "temperature must be absent so proxy defaults can apply; got: {json:#}",
    );

    // The completed tool pair (call_1) must survive.
    let has_tool_use_call_1 = messages.iter().any(|m| {
        m.get("content")
            .and_then(|c| c.as_array())
            .is_some_and(|blocks| {
                blocks.iter().any(|b| {
                    b.get("type").and_then(|t| t.as_str()) == Some("tool_use")
                        && b.get("id").and_then(|id| id.as_str()) == Some("call_1")
                })
            })
    });
    assert!(
        has_tool_use_call_1,
        "completed tool_use call_1 must survive"
    );

    let has_tool_result_call_1 = messages.iter().any(|m| {
        m.get("content")
            .and_then(|c| c.as_array())
            .is_some_and(|blocks| {
                blocks.iter().any(|b| {
                    b.get("type").and_then(|t| t.as_str()) == Some("tool_result")
                        && b.get("tool_use_id").and_then(|id| id.as_str()) == Some("call_1")
                })
            })
    });
    assert!(
        has_tool_result_call_1,
        "completed tool_result for call_1 must survive"
    );
}

#[test]
fn test_tool_result_with_images_to_anthropic() {
    let req = ConversationRequest::from_items(vec![
        ConversationItem::user("Read this"),
        ConversationItem::Assistant(AssistantItem {
            content: String::new().into(),
            tool_calls: vec![ToolCall {
                id: "call_1".into(),
                name: "read_file".to_string(),
                arguments: "{}".into(),
            }],
            model_id: None,
            model_fingerprint: None,
            reasoning_effort: None,
        }),
        ConversationItem::tool_result_with_images(
            "call_1",
            "Read image file: photo.png",
            vec![ContentPart::Image {
                url: "data:image/png;base64,iVBOR".into(),
            }],
        ),
    ]);

    let messages_req = build_messages_request(&req);

    // Find the user message that contains the tool result (the Messages API wraps tool results in user messages)
    let tool_result_msg = messages_req
        .messages
        .iter()
        .find(|m| {
            if let crate::messages::MessageContent::Blocks(blocks) = &m.content {
                blocks
                    .iter()
                    .any(|b| matches!(b, crate::messages::ContentBlock::ToolResult { .. }))
            } else {
                false
            }
        })
        .expect("Expected a message with ToolResult block");

    let crate::messages::MessageContent::Blocks(blocks) = &tool_result_msg.content else {
        panic!("Expected Blocks");
    };
    let tool_result_block = blocks
        .iter()
        .find_map(|b| {
            if let crate::messages::ContentBlock::ToolResult { content, .. } = b {
                Some(content)
            } else {
                None
            }
        })
        .unwrap();

    let crate::messages::ToolResultContent::Blocks(inner) = tool_result_block else {
        panic!("Expected ToolResultContent::Blocks, got Text");
    };
    let [t0, t1] = inner.as_slice() else {
        panic!("expected two inner blocks: {inner:?}");
    };
    assert!(
        matches!(t0, crate::messages::ContentBlock::Text { text, .. } if text == "Read image file: photo.png")
    );
    assert!(
        matches!(t1, crate::messages::ContentBlock::Image { source: crate::messages::ImageSource::Base64 { media_type, data }, .. } if media_type == "image/png" && data == "iVBOR")
    );
}

#[test]
fn forced_tool_choice_downgrades_when_thinking_active() {
    use crate::ConversationToolChoice;
    use crate::messages::ToolChoiceParam;

    fn request(
        choice: ConversationToolChoice,
        effort: Option<crate::ReasoningEffort>,
    ) -> crate::messages::MessagesRequest {
        let req = ConversationRequest {
            items: vec![ConversationItem::user("Hello")],
            model: Some("messages-compatible-model".to_string()),
            reasoning_effort: effort,
            tool_choice: Some(choice),
            tools: vec![crate::ToolSpec {
                name: "read_file".into(),
                description: None,
                parameters: serde_json::json!({"type": "object"}),
            }],
            ..Default::default()
        };
        build_messages_request(&req)
    }

    // Thinking active (any effort that maps to the Messages API): forced choices downgrade.
    for choice in [
        ConversationToolChoice::Required,
        ConversationToolChoice::Function("read_file".into()),
    ] {
        let messages = request(choice, Some(crate::ReasoningEffort::High));
        assert!(
            matches!(messages.tool_choice, Some(ToolChoiceParam::Auto)),
            "forced tool choice must downgrade to Auto while thinking is active"
        );
    }

    // Auto and None are untouched.
    let messages = request(
        ConversationToolChoice::Auto,
        Some(crate::ReasoningEffort::High),
    );
    assert!(matches!(messages.tool_choice, Some(ToolChoiceParam::Auto)));
    let messages = request(
        ConversationToolChoice::None,
        Some(crate::ReasoningEffort::High),
    );
    assert!(matches!(messages.tool_choice, Some(ToolChoiceParam::None)));

    // Without thinking (unset or effort=None) the forced choices survive.
    let messages = request(ConversationToolChoice::Required, None);
    assert!(matches!(messages.tool_choice, Some(ToolChoiceParam::Any)));
    let messages = request(
        ConversationToolChoice::Function("read_file".into()),
        Some(crate::ReasoningEffort::None),
    );
    assert!(matches!(
        messages.tool_choice,
        Some(ToolChoiceParam::Tool { name }) if name == "read_file"
    ));
}

#[test]
fn upgrade_legacy_reasoning_singular_anthropic_no_id() {
    // Messages streaming sets id = "" (see stream/messages.rs:340).
    // The upgrader must still emit a sibling carrying text and signature
    let raw = serde_json::json!({
        "type": "assistant",
        "content": "answer",
        "reasoning": {
            "text": "Let me think about this...",
            "encrypted": "signature-bytes-here",
            "id": ""
        },
        "model_id": "messages-compatible-model"
    });
    let mut seen = std::collections::HashSet::new();
    let siblings = upgrade_legacy_reasoning(&raw, &mut seen);
    assert_eq!(siblings.len(), 1);
    let Some(ConversationItem::Reasoning(r)) = siblings.first() else {
        panic!("expected Reasoning sibling: {siblings:?}");
    };
    assert_eq!(r.id, "");
    assert_eq!(r.encrypted_content.as_deref(), Some("signature-bytes-here"));
}
