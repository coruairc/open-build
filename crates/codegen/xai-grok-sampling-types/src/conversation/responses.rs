use super::*;

/// Flatten `response.output` into `ConversationItem`s, preserving emission order.
/// Replaying that order byte for byte on the next turn is what keeps the server-side prefix cache hot.
pub fn response_to_conversation_items(response: rs::Response) -> Vec<ConversationItem> {
    let indices: Vec<u32> = (0..response.output.len())
        .map(|position| u32::try_from(position).unwrap_or(u32::MAX))
        .collect();
    response_to_conversation_items_indexed(response, &indices)
        .into_iter()
        .map(|(_, item)| item)
        .collect()
}

/// Flatten `response.output` into conversation items paired with each source item's
/// original output index.
///
/// `original_indices` is parallel to `response.output`. The stream transform passes the
/// provider indexes of items that survived unknown-item splitting; callers that already
/// hold a typed response pass `0..output.len()`. The collapsed assistant owns the first
/// message or function-call index so unknown items emitted before those siblings can be
/// merged back in front of them instead of clustering ahead of the trailing assistant.
pub fn response_to_conversation_items_indexed(
    response: rs::Response,
    original_indices: &[u32],
) -> Vec<(u32, ConversationItem)> {
    let model_id = response.model.clone();
    let model_fingerprint = response
        .metadata
        .as_ref()
        .and_then(|m| m.get("system_fingerprint"))
        .cloned()
        .filter(|s| !s.is_empty());
    let reasoning_effort = response
        .reasoning
        .as_ref()
        .and_then(|r| r.effort.clone())
        .map(crate::ReasoningEffort::from_responses_api);

    let mut items: Vec<(u32, ConversationItem)> = Vec::with_capacity(response.output.len() + 1);
    let mut content = String::new();
    let mut tool_calls: Vec<ToolCall> = Vec::new();
    let mut backend_tool_count: usize = 0;
    // First collapsed message / function_call. Unknown items with a lower provider
    // index belong before this assistant, not after every earlier sibling.
    let mut assistant_index: Option<u32> = None;

    for (position, item) in response.output.into_iter().enumerate() {
        let index = original_indices
            .get(position)
            .copied()
            .unwrap_or(u32::try_from(position).unwrap_or(u32::MAX));
        match item {
            rs::OutputItem::Message(msg) => {
                assistant_index.get_or_insert(index);
                for content_part in msg.content {
                    match content_part {
                        rs::OutputMessageContent::OutputText(text_content) => {
                            if !content.is_empty() {
                                content.push('\n');
                            }
                            content.push_str(&text_content.text);
                        }
                        // A refusal is model-authored assistant text, not an absence of
                        // output. Keeping it makes the turn visible and non-empty, and
                        // the stream transform reports it as a `Refusal` stop so the
                        // caller never resamples it (mirrors the Messages backend).
                        rs::OutputMessageContent::Refusal(refusal_content) => {
                            if !content.is_empty() {
                                content.push('\n');
                            }
                            content.push_str(&refusal_content.refusal);
                        }
                    }
                }
            }
            rs::OutputItem::FunctionCall(fc) => {
                assistant_index.get_or_insert(index);
                // Tied to the assistant turn: a ToolResult must follow each one in conversation order, so they are not siblings
                tool_calls.push(ToolCall {
                    id: Arc::<str>::from(fc.call_id),
                    name: fc.name,
                    arguments: Arc::<str>::from(fc.arguments),
                });
            }
            rs::OutputItem::Reasoning(r) => {
                items.push((index, ConversationItem::Reasoning(r)));
            }
            // These calls already ran server-side; they are kept so later turns replay the same context
            rs::OutputItem::WebSearchCall(ws) => {
                backend_tool_count += 1;
                items.push((
                    index,
                    ConversationItem::BackendToolCall(BackendToolCallItem {
                        kind: BackendToolKind::WebSearch(ws),
                    }),
                ));
            }
            rs::OutputItem::CustomToolCall(ct) => {
                backend_tool_count += 1;
                items.push((
                    index,
                    ConversationItem::BackendToolCall(BackendToolCallItem {
                        kind: BackendToolKind::XSearch(ct),
                    }),
                ));
            }
            rs::OutputItem::CodeInterpreterCall(ci) => {
                backend_tool_count += 1;
                items.push((
                    index,
                    ConversationItem::BackendToolCall(BackendToolCallItem {
                        kind: BackendToolKind::CodeInterpreter(ci),
                    }),
                ));
            }
            // Hosted calls this client does not execute (MCP, computer, shell, file
            // search, compaction, and their outputs) still have to be echoed. The
            // typed enum round-trips the fields it models; unknown extra fields were
            // already dropped when the item deserialized.
            other => {
                backend_tool_count += 1;
                match serde_json::to_value(&other) {
                    Ok(raw) => items.push((
                        index,
                        ConversationItem::OpaqueOutputItem {
                            backend: ApiBackend::Responses,
                            item: raw,
                        },
                    )),
                    Err(error) => {
                        tracing::warn!(
                            %error,
                            "dropping unserializable hosted Responses output item"
                        );
                    }
                }
            }
        }
    }

    if backend_tool_count > 0 {
        tracing::info!(
            backend_tool_count,
            "response contained backend-executed tool calls"
        );
    }

    tracing::info!(model_id = %model_id, ?model_fingerprint, ?reasoning_effort, "response_to_conversation_items setting model metadata on AssistantItem");
    items.push((
        assistant_index.unwrap_or(u32::MAX),
        ConversationItem::Assistant(AssistantItem {
            content: Arc::<str>::from(content),
            tool_calls,
            model_id: Some(model_id),
            model_fingerprint,
            reasoning_effort,
        }),
    ));

    items
}

impl From<&ConversationRequest> for rs::CreateResponse {
    fn from(req: &ConversationRequest) -> Self {
        let (_, instructions) = leading_system_run(req);
        let input = build_responses_input(req);
        let tools = build_responses_tools(req);

        let tool_choice = req.tool_choice.as_ref().map(|tc| match tc {
            ConversationToolChoice::Auto => rs::ToolChoiceParam::Mode(rs::ToolChoiceOptions::Auto),
            ConversationToolChoice::None => rs::ToolChoiceParam::Mode(rs::ToolChoiceOptions::None),
            ConversationToolChoice::Required => {
                rs::ToolChoiceParam::Mode(rs::ToolChoiceOptions::Required)
            }
            ConversationToolChoice::Function(name) => {
                rs::ToolChoiceParam::Function(rs::ToolChoiceFunction { name: name.clone() })
            }
        });

        let text = req
            .json_schema
            .as_ref()
            .map(|schema| rs::ResponseTextParam {
                format: rs::TextResponseFormatConfiguration::JsonSchema(
                    rs::ResponseFormatJsonSchema {
                        description: None,
                        name: STRUCTURED_OUTPUT_SCHEMA_NAME.to_string(),
                        schema: Some(schema.clone()),
                        strict: Some(true),
                    },
                ),
                verbosity: None,
            });

        rs::CreateResponse {
            background: None,
            conversation: None,
            include: None,
            input,
            instructions,
            max_output_tokens: req.max_output_tokens,
            max_tool_calls: None,
            metadata: None,
            model: req.model.clone(),
            parallel_tool_calls: None,
            previous_response_id: None,
            prompt: None,
            prompt_cache_key: req
                .prompt_cache_key
                .clone()
                .or_else(|| req.x_grok_conv_id.clone()),
            prompt_cache_retention: None,
            reasoning: Some(rs::Reasoning {
                effort: req.reasoning_effort.map(|e| e.to_responses_api()),
                summary: crate::ReasoningSummary::default().to_responses_api(),
            }),
            safety_identifier: None,
            service_tier: None,
            store: None,
            stream: None,
            stream_options: None,
            temperature: req.temperature,
            text,
            tool_choice,
            tools: if tools.is_empty() { None } else { Some(tools) },
            top_logprobs: None,
            top_p: req.top_p,
            truncation: None,
        }
    }
}

/// The leading consecutive `System` run becomes the Responses `instructions` string,
/// joined with a blank line. Later `System` items remain input messages in order, so
/// moving them out would change the cache prefix.
///
/// Returns the number of folded items and the joined instructions (if any).
fn leading_system_run(req: &ConversationRequest) -> (usize, Option<String>) {
    let count = req
        .items
        .iter()
        .take_while(|item| matches!(item, ConversationItem::System(_)))
        .count();
    if count == 0 {
        return (0, None);
    }
    let instructions = req
        .items
        .iter()
        .take(count)
        .filter_map(|item| match item {
            ConversationItem::System(system) => Some(system.content.as_ref()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n\n");
    (count, Some(instructions))
}

/// Reasoning items stay top-level siblings rather than folding into the assistant, so the input replays the model's original order.
pub(super) fn build_responses_input(req: &ConversationRequest) -> rs::InputParam {
    let (leading_system_items, _) = leading_system_run(req);
    let items: Vec<rs::InputItem> = req
        .items
        .iter()
        .skip(leading_system_items)
        .flat_map(conversation_item_to_input_items)
        .collect();
    rs::InputParam::Items(items)
}

/// Build the ordered raw-JSON `input` array for a serialized Responses request body.
/// Known items serialize through [`conversation_item_to_input_items`]; an opaque item produced
/// by the Responses backend is inserted verbatim at its original position, and an opaque item
/// from any other backend is skipped so a retained payload never crosses providers.
pub fn build_responses_input_json(req: &ConversationRequest) -> Vec<serde_json::Value> {
    let (leading_system_items, _) = leading_system_run(req);
    let mut input = Vec::with_capacity(req.items.len());
    for item in req.items.iter().skip(leading_system_items) {
        if let ConversationItem::OpaqueOutputItem { backend, item } = item {
            if *backend == ApiBackend::Responses {
                input.push(item.clone());
            }
            continue;
        }
        for input_item in conversation_item_to_input_items(item) {
            match serde_json::to_value(input_item) {
                Ok(value) => input.push(value),
                Err(error) => {
                    tracing::warn!(%error, "dropping unserializable Responses input item");
                }
            }
        }
    }
    input
}

/// Inject the `type: "reasoning_text"` discriminator the API requires.
/// `async-openai`'s `ReasoningTextContent` has no `type` field, so it serializes to `{"text": ...}` and the API answers 400.
/// Delete this once upstream grows the field.
pub fn patch_reasoning_text_types(body: &mut serde_json::Value) {
    let Some(input) = body.get_mut("input").and_then(|v| v.as_array_mut()) else {
        return;
    };
    for item in input.iter_mut() {
        if item.get("type").and_then(|t| t.as_str()) != Some("reasoning") {
            continue;
        }
        let Some(content) = item.get_mut("content").and_then(|c| c.as_array_mut()) else {
            continue;
        };
        for c in content.iter_mut() {
            if let Some(obj) = c.as_object_mut() {
                obj.entry("type")
                    .or_insert_with(|| serde_json::Value::String("reasoning_text".into()));
            }
        }
    }
}

fn conversation_item_to_input_items(item: &ConversationItem) -> Vec<rs::InputItem> {
    match item {
        ConversationItem::System(s) => {
            vec![rs::InputItem::EasyMessage(rs::EasyInputMessage {
                r#type: rs::MessageType::Message,
                role: rs::Role::System,
                content: rs::EasyInputContent::Text(s.content.as_ref().to_owned()),
            })]
        }
        ConversationItem::User(u) => {
            let content = content_parts_to_easy_input_content(&u.content);
            vec![rs::InputItem::EasyMessage(rs::EasyInputMessage {
                r#type: rs::MessageType::Message,
                role: rs::Role::User,
                content,
            })]
        }
        ConversationItem::Reasoning(r) => {
            // `status` is output-only and rejected on input.
            let mut r = r.clone();
            r.status = None;
            vec![rs::InputItem::Item(rs::Item::Reasoning(r))]
        }
        ConversationItem::Assistant(a) => {
            let mut items = Vec::new();

            if !a.content.is_empty() {
                items.push(rs::InputItem::EasyMessage(rs::EasyInputMessage {
                    r#type: rs::MessageType::Message,
                    role: rs::Role::Assistant,
                    content: rs::EasyInputContent::Text(a.content.as_ref().to_owned()),
                }));
            }

            for tc in &a.tool_calls {
                let arguments = sanitize_tool_arguments(&tc.id, &tc.name, tc.arguments.clone());
                items.push(rs::InputItem::Item(rs::Item::FunctionCall(
                    rs::FunctionToolCall {
                        call_id: tc.id.as_ref().to_owned(),
                        name: tc.name.clone(),
                        arguments: arguments.as_ref().to_owned(),
                        id: None,
                        status: None,
                    },
                )));
            }

            items
        }
        ConversationItem::ToolResult(t) => {
            let output = if t.images.is_empty() {
                rs::FunctionCallOutput::Text(t.content.as_ref().to_owned())
            } else {
                let mut parts: Vec<rs::InputContent> =
                    vec![rs::InputContent::InputText(rs::InputTextContent {
                        text: t.content.as_ref().to_owned(),
                    })];
                for img in &t.images {
                    if let ContentPart::Image { url } = img {
                        parts.push(rs::InputContent::InputImage(rs::InputImageContent {
                            detail: rs::ImageDetail::Auto,
                            file_id: None,
                            image_url: Some(url.as_ref().to_owned()),
                        }));
                    }
                }
                rs::FunctionCallOutput::Content(parts)
            };
            vec![rs::InputItem::Item(rs::Item::FunctionCallOutput(
                rs::FunctionCallOutputItemParam {
                    call_id: t.tool_call_id.clone(),
                    output,
                    id: None,
                    status: None,
                },
            ))]
        }
        ConversationItem::BackendToolCall(b) => {
            vec![match &b.kind {
                BackendToolKind::WebSearch(ws) => {
                    rs::InputItem::Item(rs::Item::WebSearchCall(ws.clone()))
                }
                BackendToolKind::XSearch(ct) => {
                    rs::InputItem::Item(rs::Item::CustomToolCall(ct.clone()))
                }
                BackendToolKind::CodeInterpreter(ci) => {
                    rs::InputItem::Item(rs::Item::CodeInterpreterCall(ci.clone()))
                }
            }]
        }
        // Raw replay happens in `build_responses_input_json`, which can inject the
        // untyped value; the typed converter has no wire representation for it.
        ConversationItem::OpaqueOutputItem { .. } => Vec::new(),
    }
}

fn content_parts_to_easy_input_content(parts: &[ContentPart]) -> rs::EasyInputContent {
    if let [ContentPart::Text { text }] = parts {
        return rs::EasyInputContent::Text(text.as_ref().to_owned());
    }

    let items: Vec<rs::InputContent> = parts
        .iter()
        .map(|part| match part {
            ContentPart::Text { text } => rs::InputContent::InputText(rs::InputTextContent {
                text: text.as_ref().to_owned(),
            }),
            ContentPart::Image { url } => rs::InputContent::InputImage(rs::InputImageContent {
                image_url: Some(url.as_ref().to_owned()),
                file_id: None,
                detail: rs::ImageDetail::default(),
            }),
        })
        .collect();

    rs::EasyInputContent::ContentList(items)
}

/// The request's client function tools.
/// A function tool whose name collides with a backend-hosted tool is dropped: sending both is rejected as a duplicate, so the hosted tool wins.
/// Both ride the raw-JSON [`extra_tool_entries`] channel instead.
fn build_responses_tools(req: &ConversationRequest) -> Vec<rs::Tool> {
    let tools: Vec<rs::Tool> = req
        .tools
        .iter()
        .filter(|t| {
            let collides = req.hosted_tools.iter().any(|h| h.wire_name() == t.name);
            if collides {
                tracing::warn!(
                    tool = %t.name,
                    "dropping function tool that collides with a backend-hosted tool"
                );
            }
            !collides
        })
        .map(|t| {
            rs::Tool::Function(rs::FunctionTool {
                name: t.name.clone(),
                description: t.description.clone(),
                parameters: Some(t.parameters.clone()),
                strict: None,
            })
        })
        .collect();

    tools
}

/// Every hosted tool as a raw JSON entry, which the sampler client splices into the serialized `tools` array.
/// `web_search` rides it because async_openai's `rs::WebSearchToolFilters` models only `allowed_domains` and cannot carry `excluded_domains`.
/// Emitting either as a typed `rs::Tool` as well would send it twice, which the API rejects as a duplicate.
pub fn extra_tool_entries(hosted_tools: &[HostedTool]) -> Vec<serde_json::Value> {
    let mut entries = Vec::new();
    for tool in hosted_tools {
        match tool {
            HostedTool::WebSearch { options } => {
                entries.push(match options {
                    Some(o) => o.to_tool_entry(),
                    None => WebSearchOptions::default().to_tool_entry(),
                });
            }
            HostedTool::XSearch { options } => {
                entries.push(match options {
                    Some(o) => o.to_tool_entry(),
                    None => XSearchOptions::default().to_tool_entry(),
                });
            }
        }
    }
    entries
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opaque(backend: ApiBackend, item: serde_json::Value) -> ConversationItem {
        ConversationItem::OpaqueOutputItem { backend, item }
    }

    #[test]
    fn opaque_output_item_serde_tag_round_trips() {
        let raw = serde_json::json!({
            "type": "future_output_item",
            "id": "foi_123",
            "payload": { "nested": [1, 2, 3] }
        });
        let item = opaque(ApiBackend::Responses, raw.clone());

        let value = serde_json::to_value(&item).expect("opaque item serializes");
        assert_eq!(
            value.get("type").and_then(serde_json::Value::as_str),
            Some("opaque_output_item"),
            "the persisted tag is the enum's snake_case variant name: {value}"
        );

        let back: ConversationItem =
            serde_json::from_value(value).expect("opaque item deserializes");
        let ConversationItem::OpaqueOutputItem {
            backend,
            item: round_tripped,
        } = back
        else {
            panic!("expected OpaqueOutputItem, got {back:?}");
        };
        assert_eq!(backend, ApiBackend::Responses);
        assert_eq!(
            serde_json::to_string(&round_tripped).expect("serialize round-tripped item"),
            serde_json::to_string(&raw).expect("serialize original item"),
            "the raw item must survive serde byte-for-byte"
        );
    }

    #[test]
    fn opaque_replays_only_on_responses() {
        let raw = serde_json::json!({"type": "future_output_item", "id": "foi_123"});
        let req = ConversationRequest {
            items: vec![
                ConversationItem::user("before"),
                opaque(ApiBackend::Responses, raw.clone()),
                opaque(
                    ApiBackend::Messages,
                    serde_json::json!({"type": "future_block"}),
                ),
                ConversationItem::user("after"),
            ],
            ..Default::default()
        };

        let input = build_responses_input_json(&req);
        assert_eq!(
            input.len(),
            3,
            "two typed user messages plus the Responses-tagged opaque item, got: {input:?}"
        );
        assert_eq!(
            input[1], raw,
            "the Responses-tagged opaque item replays verbatim at its original position"
        );
        assert_eq!(
            input[0].get("role").and_then(serde_json::Value::as_str),
            Some("user")
        );
        assert_eq!(
            input[2].get("content").and_then(serde_json::Value::as_str),
            Some("after")
        );
    }

    #[test]
    fn messages_and_chat_converters_drop_opaque_items() {
        let req = ConversationRequest {
            items: vec![
                ConversationItem::user("hi"),
                opaque(
                    ApiBackend::Responses,
                    serde_json::json!({"type": "future_output_item"}),
                ),
            ],
            model: Some("test-model".to_string()),
            ..Default::default()
        };

        let messages = build_messages_request(&req);
        assert_eq!(
            messages.messages.len(),
            1,
            "the opaque item must not become a Messages message"
        );

        let chat = conversation_to_chat_messages(req.items.clone());
        assert_eq!(
            chat.len(),
            1,
            "the opaque item must not become a Chat message"
        );
    }
}
