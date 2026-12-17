use super::*;

impl From<ChatRequestMessage> for ConversationItem {
    fn from(msg: ChatRequestMessage) -> Self {
        match msg.role {
            Role::System => ConversationItem::System(SystemItem {
                content: Arc::<str>::from(msg.text_content()),
                synthetic_reason: SyntheticReason::Primary,
            }),
            Role::User => {
                let parts = msg
                    .content
                    .blocks()
                    .into_iter()
                    .map(|block| match block {
                        ChatContentBlock::Text { text } => ContentPart::Text {
                            text: Arc::<str>::from(text),
                        },
                        ChatContentBlock::ImageUrl { image_url } => ContentPart::Image {
                            url: Arc::<str>::from(image_url.url),
                        },
                    })
                    .collect();
                ConversationItem::User(UserItem {
                    content: parts,
                    synthetic_reason: SyntheticReason::Human,
                    cwd_generation: None,
                    prior_turn_interrupt: None,
                    prompt_index: None,
                })
            }
            Role::Assistant => {
                // Reasoning is a sibling item, which a single-item conversion cannot emit, so it is dropped here
                let content = msg.text_content();
                let model_id = msg.model_id;

                let tool_calls: Vec<ToolCall> = msg
                    .tool_calls
                    .into_iter()
                    .map(|tc| ToolCall {
                        id: Arc::<str>::from(tc.id.unwrap_or_default()),
                        name: tc.function.name,
                        arguments: Arc::<str>::from(tc.function.arguments),
                    })
                    .collect();

                ConversationItem::Assistant(AssistantItem {
                    content: Arc::<str>::from(content),
                    tool_calls,
                    model_id,
                    model_fingerprint: None,
                    reasoning_effort: None,
                })
            }
            Role::Tool => {
                let content = msg.text_content();
                ConversationItem::ToolResult(ToolResultItem {
                    tool_call_id: msg.tool_call_id.unwrap_or_default(),
                    content: Arc::<str>::from(content),
                    images: Vec::new(),
                })
            }
        }
    }
}

/// Convert a single non-`Reasoning` [`ConversationItem`].
/// The wire format carries `reasoning_content` on the *following* assistant message, which a single item cannot see.
/// Use [`conversation_to_chat_messages`] instead when reasoning must survive.
pub fn conversation_item_to_chat_message(item: ConversationItem) -> ChatRequestMessage {
    match item {
        ConversationItem::System(s) => ChatRequestMessage::system(s.content.as_ref()),
        ConversationItem::User(u) => {
            let has_images = u
                .content
                .iter()
                .any(|p| matches!(p, ContentPart::Image { .. }));
            // Collapse to a single text block when there are no images, matching the behavior from before content blocks existed
            let content = if !has_images {
                let text = u
                    .content
                    .iter()
                    .filter_map(|p| match p {
                        ContentPart::Text { text } => Some(text.as_ref()),
                        _ => None,
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                MessageContent::Text(text)
            } else {
                let blocks: Vec<ChatContentBlock> = u
                    .content
                    .into_iter()
                    .map(|part| match part {
                        ContentPart::Text { text } => ChatContentBlock::Text {
                            text: text.as_ref().to_owned(),
                        },
                        ContentPart::Image { url } => ChatContentBlock::ImageUrl {
                            image_url: ImageUrl {
                                url: url.as_ref().to_owned(),
                            },
                        },
                    })
                    .collect();
                MessageContent::Blocks(blocks)
            };
            ChatRequestMessage {
                role: Role::User,
                content,
                name: None,
                tool_calls: Vec::new(),
                tool_call_id: None,
                model_id: None,
                reasoning_content: None,
            }
        }
        ConversationItem::Assistant(a) => {
            let tool_calls: Vec<ToolCallRequest> = a
                .tool_calls
                .into_iter()
                .map(|tc| {
                    let arguments = sanitize_tool_arguments(&tc.id, &tc.name, tc.arguments.clone());
                    ToolCallRequest::function(tc.name, arguments.as_ref().to_owned())
                        .with_id(tc.id.as_ref().to_owned())
                })
                .collect();

            ChatRequestMessage {
                role: Role::Assistant,
                content: MessageContent::Text(a.content.as_ref().to_owned()),
                name: None,
                tool_calls,
                tool_call_id: None,
                model_id: a.model_id,
                reasoning_content: None,
            }
        }
        ConversationItem::ToolResult(t) => {
            if t.images.is_empty() {
                ChatRequestMessage::tool(t.tool_call_id, t.content.as_ref().to_owned())
            } else {
                let mut blocks = vec![ChatContentBlock::Text {
                    text: t.content.as_ref().to_owned(),
                }];
                for img in t.images {
                    if let ContentPart::Image { url } = img {
                        blocks.push(ChatContentBlock::ImageUrl {
                            image_url: ImageUrl {
                                url: url.as_ref().to_owned(),
                            },
                        });
                    }
                }
                ChatRequestMessage {
                    role: Role::Tool,
                    content: MessageContent::Blocks(blocks),
                    name: None,
                    tool_calls: Vec::new(),
                    tool_call_id: Some(t.tool_call_id),
                    model_id: None,
                    reasoning_content: None,
                }
            }
        }
        // Backend tool calls have no Chat Completions equivalent.
        // Emit a synthetic assistant message so the model sees context about what was searched, without breaking the message sequence
        ConversationItem::BackendToolCall(b) => ChatRequestMessage {
            role: Role::Assistant,
            content: MessageContent::Text(b.text_summary()),
            name: None,
            tool_calls: Vec::new(),
            tool_call_id: None,
            model_id: None,
            reasoning_content: None,
        },
        // The only caller folds `Reasoning` into the following assistant.
        ConversationItem::Reasoning(_) => unreachable!(
            "conversation_to_chat_messages folds Reasoning siblings; \
                 conversation_item_to_chat_message is never called with one"
        ),
        // An unknown Responses output item has no Chat Completions equivalent.
        // `conversation_to_chat_messages` drops it; a direct caller (history downgrade)
        // must not panic on a persisted variant. Empty assistant text is the non-panic
        // fallback; the downgrade bin skips the row entirely.
        ConversationItem::OpaqueOutputItem { .. } => ChatRequestMessage {
            role: Role::Assistant,
            content: MessageContent::Text(String::new()),
            name: None,
            tool_calls: Vec::new(),
            tool_call_id: None,
            model_id: None,
            reasoning_content: None,
        },
    }
}

/// The canonical conversion: each run of `Reasoning` siblings folds into the `reasoning_content` of the following `Assistant`.
/// A `BackendToolCall` in between does not break the fold, any other item clears it, and reasoning with no following assistant is dropped.
pub fn conversation_to_chat_messages(items: Vec<ConversationItem>) -> Vec<ChatRequestMessage> {
    let mut out: Vec<ChatRequestMessage> = Vec::with_capacity(items.len());
    let mut pending_reasoning: Vec<String> = Vec::new();

    for item in items {
        match item {
            ConversationItem::Reasoning(r) => {
                let text = reasoning_item_text(&r);
                if !text.is_empty() {
                    pending_reasoning.push(text);
                }
            }
            ConversationItem::Assistant(_) => {
                let mut msg = conversation_item_to_chat_message(item);
                if !pending_reasoning.is_empty() {
                    msg.reasoning_content = Some(pending_reasoning.join("\n"));
                    pending_reasoning.clear();
                }
                out.push(msg);
            }
            ConversationItem::BackendToolCall(_) => {
                // Keep `pending_reasoning` so it still folds onto the following assistant, as the Responses path does
                out.push(conversation_item_to_chat_message(item));
            }
            // A Responses-only opaque item is dropped on the Chat wire. Filter it out
            // entirely: it carries no content for this backend and must not break a run.
            ConversationItem::OpaqueOutputItem { .. } => {}
            other => {
                pending_reasoning.clear();
                out.push(conversation_item_to_chat_message(other));
            }
        }
    }

    // Final-pass sanitizer: guarantee non-empty `reasoning_content` on every assistant
    // tool-call message before it is replayed to the API. Callers that also send `tools`
    // re-run this with `include_plain_assistants = true`.
    ensure_reasoning_content_for_tool_calls(&mut out, false);
    out
}

/// Placeholder replayed for an assistant tool-call message whose `reasoning_content` is missing.
pub const REASONING_PLACEHOLDER: &str = "(reasoning content omitted)";

/// Guarantee non-empty `reasoning_content` on assistant messages before replay.
///
/// In thinking mode DeepSeek requires the reasoning trace to be passed back with a tool-call
/// chain; when the request carries `tools`, the docs require it for every prior assistant turn,
/// including ones where the model did not call a tool. `include_plain_assistants` selects that
/// stricter mode. Messages produced by older sessions or by non-thinking turns may lack it, so
/// backfill a placeholder.
pub fn ensure_reasoning_content_for_tool_calls(
    messages: &mut [ChatRequestMessage],
    include_plain_assistants: bool,
) {
    for msg in messages.iter_mut() {
        if msg.role != Role::Assistant {
            continue;
        }
        if !include_plain_assistants && msg.tool_calls.is_empty() {
            continue;
        }
        let missing = msg
            .reasoning_content
            .as_deref()
            .is_none_or(|s| s.trim().is_empty());
        if missing {
            msg.reasoning_content = Some(REASONING_PLACEHOLDER.to_owned());
        }
    }
}

/// Convert a non-stream assistant message into the full sequence of conversation
/// items it represents.
///
/// A non-streaming Chat Completions response carries the model's reasoning trace
/// in `reasoning_content` on the assistant message (there is no separate
/// channel). To round-trip it, this emits a synthesized sibling `Reasoning`
/// item, when the trace is non-empty, immediately before the `Assistant` item —
/// exactly the shape the streaming transform produces. Non-stream callers should
/// prefer this over `ConversationItem::from`, which cannot represent the sibling.
pub fn chat_response_message_to_conversation_items(
    msg: ChatResponseMessage,
) -> Vec<ConversationItem> {
    let mut items = Vec::with_capacity(2);
    if let Some(reasoning) = msg
        .reasoning_content
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        items.push(ConversationItem::Reasoning(synthesized_reasoning_item(
            reasoning,
        )));
    }
    items.push(ConversationItem::Assistant(assistant_item_from_response(
        msg,
    )));
    items
}

fn assistant_item_from_response(msg: ChatResponseMessage) -> AssistantItem {
    let content = msg.content.unwrap_or_default();

    let tool_calls: Vec<ToolCall> = msg
        .tool_calls
        .into_iter()
        .map(|tc| ToolCall {
            id: Arc::<str>::from(tc.id),
            name: tc.function.name,
            arguments: Arc::<str>::from(tc.function.arguments),
        })
        .collect();

    AssistantItem {
        content: Arc::<str>::from(content),
        tool_calls,
        model_id: None,
        model_fingerprint: None,
        reasoning_effort: None,
    }
}

/// Single-item convenience conversion: the trailing `Assistant` item only.
///
/// `reasoning_content` cannot be represented on a single item, so it is dropped
/// here; call [`chat_response_message_to_conversation_items`] to capture the
/// sibling `Reasoning` item as well.
impl From<ChatResponseMessage> for ConversationItem {
    fn from(msg: ChatResponseMessage) -> Self {
        ConversationItem::Assistant(assistant_item_from_response(msg))
    }
}

impl From<ConversationRequest> for ChatCompletionRequest {
    fn from(req: ConversationRequest) -> Self {
        let mut messages: Vec<ChatRequestMessage> = conversation_to_chat_messages(req.items);

        let tools_is_empty = req.tools.is_empty();
        if !tools_is_empty {
            // With `tools` present, DeepSeek requires reasoning_content on every prior assistant
            // turn, including turns where no tool was called.
            ensure_reasoning_content_for_tool_calls(&mut messages, true);
        }
        let tools: Option<Vec<ToolDefinition>> = if tools_is_empty {
            None
        } else {
            Some(
                req.tools
                    .into_iter()
                    .map(|t| ToolDefinition::function(t.name, t.description, t.parameters))
                    .collect(),
            )
        };

        // DeepSeek: `reasoning_effort: "none"` disables thinking; any other effort enables it.
        // With no effort configured we leave the server default (enabled) alone.
        let thinking = req.reasoning_effort.map(|effort| match effort {
            ReasoningEffort::None => ThinkingConfig::disabled(),
            _ => ThinkingConfig::enabled(),
        });
        // When no effort is configured we omit the field, and DeepSeek's server default is
        // thinking enabled, so treat unset as enabled for the tool_choice downgrade.
        let thinking_enabled = thinking.is_none_or(ThinkingConfig::is_enabled);

        // only set `tool_choice` when there are `tools` to avoid OpenAI client errors.
        // DeepSeek rejects `required`/named tool choices while thinking is enabled (400), so
        // downgrade them to `auto` for thinking models.
        let tool_choice = req
            .tool_choice
            .filter(|_| !tools_is_empty)
            .map(|tc| match tc {
                ConversationToolChoice::Auto => ToolChoice::auto(),
                ConversationToolChoice::None => ToolChoice::none(),
                ConversationToolChoice::Required if thinking_enabled => ToolChoice::auto(),
                ConversationToolChoice::Required => ToolChoice::required(),
                ConversationToolChoice::Function(_) if thinking_enabled => ToolChoice::auto(),
                ConversationToolChoice::Function(name) => ToolChoice::function(name),
            });

        let response_format = req
            .json_schema
            .map(|schema| rs::ResponseFormat::JsonSchema {
                json_schema: rs::ResponseFormatJsonSchema {
                    description: None,
                    name: STRUCTURED_OUTPUT_SCHEMA_NAME.to_string(),
                    schema: Some(schema),
                    strict: Some(true),
                },
            });

        ChatCompletionRequest {
            model: req.model,
            messages,
            temperature: req.temperature,
            max_tokens: req.max_output_tokens,
            top_p: req.top_p,
            frequency_penalty: None,
            presence_penalty: None,
            user: None,
            tools,
            tool_choice,
            search_parameters: None,
            response_format,
            reasoning_effort: req.reasoning_effort,
            thinking,
            x_grok_conv_id: req.x_grok_conv_id,
            x_grok_req_id: req.x_grok_req_id,
            x_grok_session_id: req.x_grok_session_id,
            x_grok_turn_idx: req.x_grok_turn_idx,
            x_grok_transient_retry: req.x_grok_transient_retry,
            x_grok_agent_id: req.x_grok_agent_id,
            x_grok_deployment_id: req.x_grok_deployment_id,
            x_grok_user_id: req.x_grok_user_id,
            trace: None,
            traceparent: req.traceparent,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn assistant_with_tool_call() -> ConversationItem {
        ConversationItem::Assistant(AssistantItem {
            content: Arc::<str>::from(""),
            tool_calls: vec![ToolCall {
                id: Arc::<str>::from("call_1"),
                name: "read_file".to_owned(),
                arguments: Arc::<str>::from("{\"path\":\"a\"}"),
            }],
            model_id: Some("deepseek-v4-pro".to_owned()),
            model_fingerprint: None,
            reasoning_effort: None,
        })
    }

    #[test]
    fn tool_call_without_reasoning_gets_placeholder() {
        let messages = conversation_to_chat_messages(vec![assistant_with_tool_call()]);
        assert_eq!(
            messages[0].reasoning_content.as_deref(),
            Some(REASONING_PLACEHOLDER)
        );
    }

    #[test]
    fn tool_call_with_reasoning_is_preserved() {
        let messages = conversation_to_chat_messages(vec![
            ConversationItem::Reasoning(synthesized_reasoning_item("because".to_owned())),
            assistant_with_tool_call(),
        ]);
        assert_eq!(messages[0].reasoning_content.as_deref(), Some("because"));
    }

    #[test]
    fn plain_assistant_without_tools_is_left_alone() {
        let messages =
            conversation_to_chat_messages(vec![ConversationItem::Assistant(AssistantItem {
                content: Arc::<str>::from("hi"),
                tool_calls: Vec::new(),
                model_id: None,
                model_fingerprint: None,
                reasoning_effort: None,
            })]);
        assert_eq!(messages[0].reasoning_content, None);
    }

    #[test]
    fn plain_assistant_backfilled_when_request_carries_tools() {
        let mut messages =
            conversation_to_chat_messages(vec![ConversationItem::Assistant(AssistantItem {
                content: Arc::<str>::from("hi"),
                tool_calls: Vec::new(),
                model_id: None,
                model_fingerprint: None,
                reasoning_effort: None,
            })]);
        ensure_reasoning_content_for_tool_calls(&mut messages, true);
        assert_eq!(
            messages[0].reasoning_content.as_deref(),
            Some(REASONING_PLACEHOLDER)
        );
    }

    /// The system prompt and tool definitions must be byte-identical and in a stable order across
    /// turns so the provider's prompt cache keeps hitting; only the conversational tail may change.
    #[test]
    fn system_and_tools_prefix_is_stable_across_turns() {
        fn tool(name: &str) -> ToolSpec {
            ToolSpec {
                name: name.to_owned(),
                description: Some(format!("{name} tool")),
                parameters: serde_json::json!({"type": "object"}),
            }
        }
        let tools = vec![tool("read_file"), tool("bash")];
        let build = |tail: &str| {
            ConversationRequest::from_items(vec![
                ConversationItem::system("SYSTEM PROMPT"),
                ConversationItem::user("first"),
                ConversationItem::assistant_with_model("ok", "deepseek-v4-pro"),
                ConversationItem::user(tail),
            ])
            .with_tools(tools.clone())
        };

        let a: ChatCompletionRequest = build("turn two").into();
        let b: ChatCompletionRequest = build("a completely different later turn").into();

        // System prompt is identical byte-for-byte.
        assert_eq!(a.messages[0].text_content(), "SYSTEM PROMPT");
        assert_eq!(
            serde_json::to_string(&a.messages[0]).unwrap(),
            serde_json::to_string(&b.messages[0]).unwrap()
        );

        // Tools are present and in the same order for both turns.
        let names = |r: &ChatCompletionRequest| {
            r.tools
                .as_ref()
                .unwrap()
                .iter()
                .map(|t| t.function.name.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(names(&a), vec!["read_file", "bash"]);
        assert_eq!(names(&b), vec!["read_file", "bash"]);
        assert_eq!(
            serde_json::to_string(a.tools.as_ref().unwrap()).unwrap(),
            serde_json::to_string(b.tools.as_ref().unwrap()).unwrap()
        );
    }

    #[test]
    fn thinking_config_serializes_as_deepseek_expects() {
        assert_eq!(
            serde_json::to_value(ThinkingConfig::enabled()).unwrap(),
            serde_json::json!({"type": "enabled"})
        );
        assert_eq!(
            serde_json::to_value(ThinkingConfig::disabled()).unwrap(),
            serde_json::json!({"type": "disabled"})
        );
    }
}
