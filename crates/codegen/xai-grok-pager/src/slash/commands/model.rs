//! `/model` (alias `/m`) switches the model and optionally its context window and reasoning effort.
//! A trailing space after the picked model re-opens the dropdown into a window sub-menu when the model offers several, then the effort sub-menu.

use agent_client_protocol as acp;
use xai_grok_shell::sampling::types::{ReasoningEffortOption, supports_reasoning_effort_meta};

use crate::acp::model_state::{ModelState, provider_for, provider_name_for};
use crate::app::actions::{Action, ModelChoice};
use crate::slash::command::{
    AppCtx, ArgItem, CommandExecCtx, CommandResult, SlashCommand, slash_meta,
};
use crate::slash::commands::context_window::{
    format_window, parse_window_token, supported_window, unknown_window_error, window_arg_items,
};
use crate::slash::commands::effort_levels::build_effort_arg_items;

/// Switch the active model (and optionally its reasoning effort).
pub struct ModelCommand;

impl SlashCommand for ModelCommand {
    slash_meta! {
        name: "model",
        aliases: ["m"],
        description: "Switch the active model",
        usage: "/model <name> [window] [effort]",
        takes_args: true,
        args_required: true,
        session_scoped: true,
        // The dashboard offers `/model` to pick the model for the next spawned agent (intercepted in `dispatch_dashboard_dispatch_slash`).
        offered_when_session_less: true,
        arg_placeholder: "<model> [window] [effort]",
    }

    fn suggest_args(&self, ctx: &AppCtx, args_query: &str) -> Option<Vec<ArgItem>> {
        if ctx.models.is_empty() {
            return None;
        }

        match chained_phase(ctx.models, args_query) {
            Some(ChainedPhase::Window { model_id, prefix }) => {
                Some(build_window_items(ctx.models, &model_id, &prefix))
            }
            Some(ChainedPhase::Effort { model_id, prefix }) => {
                Some(build_effort_items(ctx.models, &model_id, &prefix))
            }
            Some(ChainedPhase::Done) => None,
            None => Some(build_model_items(ctx.models)),
        }
    }

    fn preselected_arg(&self, ctx: &AppCtx, args_query: &str) -> Option<String> {
        // A typed filter leaves the opening row to the match ranking
        let fresh = |prefix: &str| args_query.trim_end().eq_ignore_ascii_case(prefix);
        match chained_phase(ctx.models, args_query)? {
            ChainedPhase::Window { model_id, prefix } if fresh(&prefix) => {
                let window = ctx.models.window_after_switch_to(&model_id)?;
                Some(window_insert_text(ctx.models, &model_id, &prefix, window))
            }
            ChainedPhase::Effort { model_id, prefix } if fresh(&prefix) => {
                let option = ctx.models.preselected_effort_option_for(&model_id)?;
                Some(effort_insert_text(&prefix, &option))
            }
            ChainedPhase::Window { .. } | ChainedPhase::Effort { .. } | ChainedPhase::Done => None,
        }
    }

    fn run(&self, ctx: &mut CommandExecCtx, args: &str) -> CommandResult {
        let trimmed = args.trim();
        if trimmed.is_empty() {
            return CommandResult::Error("Usage: /model <name> [window] [effort]".into());
        }

        // Prefer an exact full-string catalog match first. Model display names often contain spaces ("open-build 4.5").
        // If we split on the last token first, a shorter catalog entry ("open-build") would steal the prefix and treat "4.5" as an effort level
        if let Some(id) = ctx.models.resolve_by_name_or_id(trimmed) {
            return CommandResult::Action(Action::SetDefaultModel(id));
        }

        // A trailing window or effort after the model is a session switch
        let (id, rest) = match split_model_rest_checked(ctx.models, trimmed) {
            Ok(Some(pair)) => pair,
            Ok(None) => return CommandResult::Error(format!("Unknown model: {trimmed}")),
            Err(message) => return CommandResult::Error(message),
        };
        let windows = ctx.models.context_window_options_for(&id);
        let (window, effort_token) = match split_window_effort(rest, &windows) {
            Ok(split) => split,
            Err(message) => return CommandResult::Error(message),
        };

        // A window alone keeps the current model's effort, like `/context-window`
        if let Some(window) = window
            && effort_token.is_empty()
        {
            let effort = ctx
                .models
                .reasoning_effort
                .filter(|_| ctx.models.current.as_ref() == Some(&id));
            return CommandResult::Action(Action::SwitchModel(ModelChoice {
                model_id: id,
                effort,
                context_window_selection: Some(window),
            }));
        }
        match ctx.models.resolve_effort_for_model(&id, effort_token) {
            Ok(effort) => CommandResult::Action(Action::SwitchModel(ModelChoice {
                model_id: id,
                effort: Some(effort),
                context_window_selection: window,
            })),
            Err(err) => CommandResult::Error(err.message()),
        }
    }
}

fn supports_reasoning_effort(info: &acp::ModelInfo) -> bool {
    supports_reasoning_effort_meta(info.meta.as_ref())
}

/// The arg picker title for the `/model` sub-menu that `args_query` has reached.
pub(crate) fn picker_title(models: &ModelState, args_query: &str) -> &'static str {
    match chained_phase(models, args_query) {
        Some(ChainedPhase::Window { .. }) => "Pick context window",
        Some(ChainedPhase::Effort { .. }) => "Pick reasoning effort",
        Some(ChainedPhase::Done) | None => "Pick model",
    }
}

/// Which chained sub-menu the typed args have reached.
enum ChainedPhase {
    Window {
        model_id: acp::ModelId,
        prefix: String,
    },
    Effort {
        model_id: acp::ModelId,
        prefix: String,
    },
    Done,
}

/// The sub-menu for `args_query`, or `None` while the user is still picking a model.
fn chained_phase(models: &ModelState, args_query: &str) -> Option<ChainedPhase> {
    let (id, key, rest) = match longest_chained_prefix(models, args_query)? {
        ChainedPrefixMatch::Unique(id, key, rest) => (id, key, rest),
        // An ambiguous bare name must not open a sub-menu for an arbitrary row.
        ChainedPrefixMatch::Ambiguous(_) => return None,
    };
    let model_id = id.clone();
    let windows = models.context_window_options_for(&model_id);
    let reasoning = models
        .available
        .get(&model_id)
        .is_some_and(supports_reasoning_effort);

    let phase = match committed_first_token(rest) {
        // A committed window advances the chain to the effort phase
        Some(first)
            if parse_window_token(first).is_some_and(|window| windows.contains(&window)) =>
        {
            if reasoning {
                ChainedPhase::Effort {
                    model_id,
                    prefix: format!("{key} {first}"),
                }
            } else {
                ChainedPhase::Done
            }
        }
        // Any other committed token is a typed effort
        Some(_) if reasoning => ChainedPhase::Effort {
            model_id,
            prefix: key.to_string(),
        },
        // A longer model name may still match ("Foo Bar" after "Foo")
        Some(_) => return None,
        None if windows.len() > 1 => {
            // A partial token that can't start any window row ("open-build 4.7 hi") is a typed effort
            if starts_a_window(&windows, rest.trim_start()) {
                ChainedPhase::Window {
                    model_id,
                    prefix: key.to_string(),
                }
            } else if reasoning {
                ChainedPhase::Effort {
                    model_id,
                    prefix: key.to_string(),
                }
            } else {
                return None;
            }
        }
        None if reasoning => ChainedPhase::Effort {
            model_id,
            prefix: key.to_string(),
        },
        None => ChainedPhase::Done,
    };
    Some(phase)
}

/// The first token is committed once whitespace follows it.
fn committed_first_token(rest: &str) -> Option<&str> {
    let rest_trimmed = rest.trim_start();
    match rest_trimmed.split_once(char::is_whitespace) {
        Some((first, _)) => Some(first),
        None if !rest_trimmed.is_empty() && rest.ends_with(char::is_whitespace) => {
            Some(rest_trimmed)
        }
        None => None,
    }
}

/// Whether a partial token can still grow into one of the window rows (an empty partial always can).
fn starts_a_window(windows: &[u64], partial: &str) -> bool {
    let partial = partial.to_ascii_lowercase();
    windows.iter().any(|&window| {
        format_window(window).starts_with(&partial) || window.to_string().starts_with(&partial)
    })
}

fn split_on_model_key<'a>(args: &'a str, key: &str) -> Option<&'a str> {
    let rest = args.get(key.len()..)?;
    if args
        .get(..key.len())
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case(key))
        && rest.starts_with(char::is_whitespace)
    {
        Some(rest)
    } else {
        None
    }
}

/// Whether picking this model chains into a sub-menu (windows or effort).
fn has_chained_args(models: &ModelState, id: &acp::ModelId, info: &acp::ModelInfo) -> bool {
    supports_reasoning_effort(info) || models.context_window_options_for(id).len() > 1
}

enum ChainedPrefixMatch<'a> {
    Unique(&'a acp::ModelId, String, &'a str),
    /// Two or more models match the same longest key (e.g. a display name
    /// shared by two providers). Carries the matching keys for the error.
    Ambiguous(Vec<String>),
}

/// The longest name or id that prefixes `args` among models with a sub-menu, and the text after it.
/// The matched key is owned: it may be the synthesized `provider/model` form.
/// Tracks every matching model so an ambiguous bare name is a hard failure
/// rather than a silent first-row pick (PLAN-2 / T-09-08).
fn longest_chained_prefix<'a>(
    models: &'a ModelState,
    args: &'a str,
) -> Option<ChainedPrefixMatch<'a>> {
    let ambiguous = ambiguous_display_names(models);
    let mut matches: Vec<(&'a acp::ModelId, String, &'a str)> = Vec::new();
    for (id, info) in models
        .available
        .iter()
        .filter(|(id, info)| has_chained_args(models, id, info))
    {
        let name = info.name.as_str();
        let id_str = id.0.as_ref();
        // A shared display name makes the picker insert the qualified
        // `provider/model` form, so the chain must split on it too.
        let qualified = qualified_insert_id(id, info, &ambiguous);
        let mut keys: Vec<&str> = vec![name, id_str];
        if let Some(qualified) = qualified.as_deref() {
            keys.push(qualified);
        }
        let mut best_for_model: Option<(String, &'a str)> = None;
        for key in keys {
            if let Some(rest) = split_on_model_key(args, key)
                && best_for_model
                    .as_ref()
                    .is_none_or(|(prev, _)| key.len() > prev.len())
            {
                best_for_model = Some((key.to_string(), rest));
            }
        }
        if let Some((key, rest)) = best_for_model {
            matches.push((id, key, rest));
        }
    }
    if matches.is_empty() {
        return None;
    }
    let max_len = matches
        .iter()
        .map(|(_, key, _)| key.len())
        .max()
        .unwrap_or(0);
    let mut winners: Vec<(&'a acp::ModelId, String, &'a str)> = matches
        .into_iter()
        .filter(|(_, key, _)| key.len() == max_len)
        .collect();
    if winners.len() == 1 {
        let (id, key, rest) = winners.remove(0);
        Some(ChainedPrefixMatch::Unique(id, key, rest))
    } else {
        Some(ChainedPrefixMatch::Ambiguous(
            winners.into_iter().map(|(_, key, _)| key).collect(),
        ))
    }
}

fn split_model_rest_checked<'a>(
    models: &'a ModelState,
    args: &'a str,
) -> Result<Option<(acp::ModelId, &'a str)>, String> {
    match longest_chained_prefix(models, args) {
        None => Ok(None),
        Some(ChainedPrefixMatch::Ambiguous(matches)) => Err(format!(
            "Ambiguous model \"{}\"; qualify it as provider/model",
            matches.join(", ")
        )),
        Some(ChainedPrefixMatch::Unique(id, _, rest)) => {
            let rest = rest.trim();
            Ok((!rest.is_empty()).then(|| (id.clone(), rest)))
        }
    }
}

fn split_model_rest<'a>(models: &'a ModelState, args: &'a str) -> Option<(acp::ModelId, &'a str)> {
    split_model_rest_checked(models, args).ok().flatten()
}

/// A window is always the first token, and the remaining words are the effort.
fn split_window_effort<'a>(
    rest: &'a str,
    windows: &[u64],
) -> Result<(Option<std::num::NonZeroU64>, &'a str), String> {
    let (first, tail) = match rest.split_once(char::is_whitespace) {
        Some((first, tail)) => (first, tail.trim()),
        None => (rest, ""),
    };
    if windows.is_empty() || parse_window_token(first).is_none() {
        return Ok((None, rest));
    }
    match supported_window(first, windows) {
        Some(window) => Ok((Some(window), tail)),
        None => Err(unknown_window_error(first, windows)),
    }
}

/// Display names (ASCII-case-insensitive) shared by two or more picker rows.
/// A shared name makes the rows insert the qualified `provider/model` form so
/// the selection cannot cross providers (D-09-04).
fn ambiguous_display_names(models: &ModelState) -> std::collections::HashSet<String> {
    let mut counts: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for info in models.available.values() {
        *counts.entry(info.name.to_ascii_lowercase()).or_default() += 1;
    }
    counts
        .into_iter()
        .filter(|(_, count)| *count > 1)
        .map(|(name, _)| name)
        .collect()
}

/// The qualified `provider/<catalog id>` insert form for a row whose display
/// name is shared; `None` when the name is unique or the entry carries no
/// provider meta (a unique display name still inserts the name so existing
/// flows keep working).
fn qualified_insert_id(
    id: &acp::ModelId,
    info: &acp::ModelInfo,
    ambiguous: &std::collections::HashSet<String>,
) -> Option<String> {
    if !ambiguous.contains(&info.name.to_ascii_lowercase()) {
        return None;
    }
    let provider = provider_for(info)?;
    Some(format!("{provider}/{}", id.0.as_ref()))
}

/// One row per logical model.
fn build_model_items(models: &ModelState) -> Vec<ArgItem> {
    let current_id = models.current.as_ref();
    let ambiguous = ambiguous_display_names(models);
    let mut items: Vec<ArgItem> = Vec::with_capacity(models.available.len());
    for (id, info) in &models.available {
        let is_current = current_id == Some(id);
        let chains = has_chained_args(models, id, info);

        // The provider label groups the picker visually (`Provider · Name`);
        // rows without provider meta keep the bare name.
        let label = match provider_name_for(info) {
            Some(provider) => format!("{provider} · {}", info.name),
            None => info.name.clone(),
        };
        let display = if is_current {
            format!("{label} (current)")
        } else {
            label
        };

        let qualified = qualified_insert_id(id, info, &ambiguous);
        let insert_base = qualified.clone().unwrap_or_else(|| info.name.clone());
        // The trailing space makes Enter advance to the window or effort phase instead of submitting
        let insert_text = if chains {
            format!("{insert_base} ")
        } else {
            insert_base
        };
        let match_text = match qualified {
            // The matcher sees both the display name and the qualified form.
            Some(qualified) => format!("{} {}", info.name, qualified),
            None => info.name.clone(),
        };

        items.push(ArgItem {
            display,
            match_text,
            insert_text,
            description: info.description.clone().unwrap_or_default(),
        });
    }
    items
}

/// One row per selectable window for the `/model` chained window phase.
fn build_window_items(models: &ModelState, model_id: &acp::ModelId, prefix: &str) -> Vec<ArgItem> {
    let windows = models.context_window_options_for(model_id);
    // Only the current model has an active window
    let active = (models.current.as_ref() == Some(model_id))
        .then(|| models.get_context_window())
        .flatten();
    let default = models.model_default_window(model_id);
    window_arg_items(&windows, active, default, |_, window| {
        window_insert_text(models, model_id, prefix, window)
    })
}

fn window_insert_text(
    models: &ModelState,
    model_id: &acp::ModelId,
    prefix: &str,
    window: u64,
) -> String {
    let chains_to_effort = models
        .available
        .get(model_id)
        .is_some_and(supports_reasoning_effort);
    let label = format_window(window);
    if chains_to_effort {
        format!("{prefix} {label} ")
    } else {
        format!("{prefix} {label}")
    }
}

/// One row per effort level for the `/model` chained effort phase.
/// `prefix` is the name or catalog id the user typed. `insert_text` is `"{prefix} {effort}"`.
fn build_effort_items(models: &ModelState, model_id: &acp::ModelId, prefix: &str) -> Vec<ArgItem> {
    if !models.available.contains_key(model_id) {
        return Vec::new();
    }
    let is_current_model = models.current.as_ref() == Some(model_id);
    let options = models.reasoning_effort_options_for(model_id);
    build_effort_arg_items(
        &options,
        models.reasoning_effort,
        is_current_model,
        |option| effort_insert_text(prefix, option),
    )
}

fn effort_insert_text(prefix: &str, option: &ReasoningEffortOption) -> String {
    format!("{prefix} {}", option.id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::num::NonZeroU64;
    use std::sync::Arc;
    use xai_grok_shell::sampling::types::ReasoningEffort;
    use xai_grok_test_support::acp_fixtures;

    fn model_with_reasoning(id: &str, name: &str) -> (acp::ModelId, acp::ModelInfo) {
        let id = acp::ModelId::new(Arc::from(id));
        let mut meta = serde_json::Map::new();
        meta.insert(
            "supportsReasoningEffort".into(),
            serde_json::Value::Bool(true),
        );
        let info = acp::ModelInfo::new(id.clone(), name.to_string())
            .meta(serde_json::Value::Object(meta).as_object().cloned());
        (id, info)
    }

    fn plain_model(id: &str, name: &str) -> (acp::ModelId, acp::ModelInfo) {
        let id = acp::ModelId::new(Arc::from(id));
        let info = acp::ModelInfo::new(id.clone(), name.to_string());
        (id, info)
    }

    static EMPTY_BUNDLE: crate::app::bundle::BundleState = crate::app::bundle::BundleState {
        has_cache: false,
        version: String::new(),
        personas: Vec::new(),
        roles: Vec::new(),
        agents: Vec::new(),
        skills: Vec::new(),
        persona_details: Vec::new(),
        role_details: Vec::new(),
    };

    fn dummy_exec_ctx(models: &ModelState) -> CommandExecCtx<'_> {
        CommandExecCtx {
            models,
            session_id: None,
            bundle_state: &EMPTY_BUNDLE,
            screen_mode: crate::app::ScreenMode::Inline,
            billing_surface_visible: true,
            usage_command_visible: true,
            pager_state: crate::settings::PagerLocalSnapshot {
                multiline_mode: false,
                yolo_mode: false,
                ..crate::settings::PagerLocalSnapshot::default()
            },
        }
    }

    fn model_with_windows_and_reasoning(id: &str, name: &str) -> (acp::ModelId, acp::ModelInfo) {
        let info = acp_fixtures::model_info_with_meta(
            id,
            name,
            serde_json::json!({
                "supportsReasoningEffort": true,
                "totalContextTokens": 256_000,
                "contextWindows": [256_000, 500_000],
            }),
        );
        (acp_fixtures::model_id(id), info)
    }

    fn app_ctx(models: &ModelState) -> AppCtx<'_> {
        AppCtx {
            models,
            cwd: std::path::Path::new("."),
            has_session_announcements: false,
            billing_surface_visible: true,
            usage_command_visible: true,
            workflows_available: true,
            saved_workflows: &[],
            workflow_runs: &[],
            screen_mode: crate::app::ScreenMode::Fullscreen,
            current_title: None,
        }
    }

    #[test]
    fn split_model_rest_keeps_a_multi_word_label() {
        let mut state = ModelState::default();
        let (id, info) = model_with_reasoning("deepseek-4.7", "open-build 4.7");
        state.available.insert(id.clone(), info);
        assert_eq!(
            split_model_rest(&state, "open-build 4.7 Extra High")
                .map(|(model, token)| { (model.0.to_string(), token.to_string()) }),
            Some(("deepseek-4.7".to_string(), "Extra High".to_string()))
        );
        assert_eq!(
            split_model_rest(&state, "open-build 4.7 high").map(|(_, token)| token),
            Some("high")
        );
        assert!(split_model_rest(&state, "open-build 4.7").is_none());
        assert_eq!(
            split_model_rest(&state, "deepseek-4.7 Extra High")
                .map(|(model, token)| (model.0.to_string(), token.to_string())),
            Some(("deepseek-4.7".to_string(), "Extra High".to_string()))
        );
    }

    #[test]
    fn window_phase_sits_between_model_and_effort() {
        let mut state = ModelState::default();
        let (id, info) = model_with_windows_and_reasoning("deepseek-4.7", "open-build 4.7");
        state.available.insert(id, info);
        let cmd = ModelCommand;
        let ctx = app_ctx(&state);

        // A trailing space after the model opens the window phase
        let items = cmd
            .suggest_args(&ctx, "open-build 4.7 ")
            .expect("window rows after the model");
        let [first, second] = items.as_slice() else {
            panic!("expected 2 window rows: {items:?}");
        };
        assert_eq!(first.display, "256k");
        // The trailing space chains into the effort phase
        assert_eq!(second.insert_text, "open-build 4.7 500k ");

        // A committed window advances to the effort phase with the longer prefix
        let items = cmd
            .suggest_args(&ctx, "open-build 4.7 500k ")
            .expect("effort rows after a committed window");
        assert_eq!(
            items.first().map(|item| item.insert_text.as_str()),
            Some("open-build 4.7 500k xhigh")
        );

        // A partial that can't start any window row falls back to the effort rows
        let items = cmd
            .suggest_args(&ctx, "open-build 4.7 hi")
            .expect("effort rows for a typed effort filter");
        assert!(
            items
                .iter()
                .any(|item| item.insert_text == "open-build 4.7 high"),
            "typed effort must keep the effort rows up: {items:?}"
        );

        // The fresh window menu preselects the default
        assert_eq!(
            cmd.preselected_arg(&ctx, "open-build 4.7 ").as_deref(),
            Some("open-build 4.7 256k ")
        );
    }

    #[test]
    fn picker_title_follows_the_chained_phase() {
        let mut state = ModelState::default();
        let (id, info) = model_with_windows_and_reasoning("deepseek-4.7", "open-build 4.7");
        state.available.insert(id, info);

        assert_eq!(picker_title(&state, ""), "Pick model");
        assert_eq!(
            picker_title(&state, "open-build 4.7 "),
            "Pick context window"
        );
        assert_eq!(
            picker_title(&state, "open-build 4.7 500k "),
            "Pick reasoning effort"
        );
    }

    #[test]
    fn a_non_window_partial_keeps_the_model_rows() {
        let mut state = ModelState::default();
        let info = acp_fixtures::model_info_with_meta(
            "foo",
            "Foo",
            serde_json::json!({ "contextWindows": [256_000, 500_000] }),
        );
        state.available.insert(acp_fixtures::model_id("foo"), info);
        let (id, info) = plain_model("foo-bar", "Foo Bar");
        state.available.insert(id, info);
        let ctx = app_ctx(&state);

        let items = ModelCommand
            .suggest_args(&ctx, "Foo B")
            .expect("model rows while the partial can't start a window");

        assert!(
            items.iter().any(|item| item.insert_text == "Foo Bar"),
            "items={items:?}"
        );
    }

    #[test]
    fn run_parses_window_and_effort_after_the_model() {
        let mut state = ModelState::default();
        let (id, info) = model_with_windows_and_reasoning("deepseek-4.7", "open-build 4.7");
        state.available.insert(id, info);
        let mut ctx = dummy_exec_ctx(&state);

        match ModelCommand.run(&mut ctx, "open-build 4.7 500k") {
            CommandResult::Action(Action::SwitchModel(ModelChoice {
                model_id,
                effort,
                context_window_selection,
            })) => {
                assert_eq!(model_id.0.as_ref(), "deepseek-4.7");
                assert_eq!(
                    effort, None,
                    "a window alone on another model sends no effort"
                );
                assert_eq!(context_window_selection, NonZeroU64::new(500_000));
            }
            other => panic!("expected window-only switch, got {other:?}"),
        }

        match ModelCommand.run(&mut ctx, "open-build 4.7 500k high") {
            CommandResult::Action(Action::SwitchModel(ModelChoice {
                model_id,
                effort,
                context_window_selection,
            })) => {
                assert_eq!(model_id.0.as_ref(), "deepseek-4.7");
                assert_eq!(effort, Some(ReasoningEffort::High));
                assert_eq!(context_window_selection, NonZeroU64::new(500_000));
            }
            other => panic!("expected window+effort switch, got {other:?}"),
        }

        // An effort with no window leaves the window unset
        match ModelCommand.run(&mut ctx, "open-build 4.7 high") {
            CommandResult::Action(Action::SwitchModel(ModelChoice {
                effort,
                context_window_selection,
                ..
            })) => {
                assert_eq!(effort, Some(ReasoningEffort::High));
                assert_eq!(context_window_selection, None);
            }
            other => panic!("expected effort-only switch, got {other:?}"),
        }

        // A parseable but unoffered window gets the window error with the offered list
        match ModelCommand.run(&mut ctx, "open-build 4.7 1m") {
            CommandResult::Error(msg) => {
                assert!(msg.contains("unknown context window '1m'"), "msg={msg}");
                assert!(msg.contains("256k, 500k"), "msg={msg}");
            }
            other => panic!("expected window error, got {other:?}"),
        }
    }

    #[test]
    fn window_only_pick_keeps_the_current_models_effort() {
        let mut state = ModelState::default();
        let (id, info) = model_with_windows_and_reasoning("deepseek-4.7", "open-build 4.7");
        state.available.insert(id.clone(), info);
        state.current = Some(id);
        state.reasoning_effort = Some(ReasoningEffort::Low);
        let mut ctx = dummy_exec_ctx(&state);

        let result = ModelCommand.run(&mut ctx, "open-build 4.7 500k");

        assert!(
            matches!(
                result,
                CommandResult::Action(Action::SwitchModel(ModelChoice {
                    effort: Some(ReasoningEffort::Low),
                    ..
                }))
            ),
            "got {result:?}"
        );
    }

    #[test]
    fn picker_preselects_the_window_the_switch_uses() {
        let mut state = ModelState::default();
        let (current, current_info) =
            model_with_windows_and_reasoning("deepseek-4.7", "open-build 4.7");
        let (listed, listed_info) =
            model_with_windows_and_reasoning("deepseek-4.8", "open-build 4.8");
        let unlisted_info = acp_fixtures::model_info_with_meta(
            "deepseek-4.5",
            "open-build 4.5",
            serde_json::json!({
                "supportsReasoningEffort": true,
                "totalContextTokens": 256_000,
                "contextWindows": [128_000, 256_000],
            }),
        );
        state.available.insert(current.clone(), current_info);
        state.available.insert(listed, listed_info);
        state
            .available
            .insert(acp_fixtures::model_id("deepseek-4.5"), unlisted_info);
        state.current = Some(current);
        state.context_window_selection = Some(500_000);
        let ctx = app_ctx(&state);

        let listed_row = ModelCommand.preselected_arg(&ctx, "open-build 4.8 ");
        let unlisted_row = ModelCommand.preselected_arg(&ctx, "open-build 4.5 ");

        assert_eq!(listed_row.as_deref(), Some("open-build 4.8 500k "));
        assert_eq!(unlisted_row.as_deref(), Some("open-build 4.5 256k "));
    }

    #[test]
    fn empty_query_returns_one_row_per_logical_model() {
        let mut state = ModelState::default();
        let (rid, rinfo) = model_with_reasoning("reasoning-x", "Reasoning X");
        let (pid, pinfo) = plain_model("deepseek-4.5", "open-build 4.5");
        state.available.insert(rid, rinfo);
        state.available.insert(pid, pinfo);

        let cmd = ModelCommand;
        let ctx = AppCtx {
            models: &state,
            cwd: std::path::Path::new("."),
            has_session_announcements: false,
            billing_surface_visible: true,
            usage_command_visible: true,
            workflows_available: true,
            saved_workflows: &[],
            workflow_runs: &[],
            screen_mode: crate::app::ScreenMode::Fullscreen,
            current_title: None,
        };
        let items = cmd.suggest_args(&ctx, "").unwrap();
        assert_eq!(items.len(), 2, "model phase: one row per logical model");

        // A reasoning model has a trailing space in insert_text
        // The prompt widget reads it to keep the dropdown open after Enter so the effort sub-menu can render
        let reasoning = items
            .iter()
            .find(|i| i.match_text == "Reasoning X")
            .unwrap();
        assert_eq!(reasoning.insert_text, "Reasoning X ");

        // A plain model has no trailing space, so Enter commits immediately
        let plain = items
            .iter()
            .find(|i| i.match_text == "open-build 4.5")
            .unwrap();
        assert_eq!(plain.insert_text, "open-build 4.5");
    }

    #[test]
    fn trailing_space_after_reasoning_model_enters_effort_phase() {
        let mut state = ModelState::default();
        let (id, info) = model_with_reasoning("reasoning-x", "Reasoning X");
        state.available.insert(id, info);

        let cmd = ModelCommand;
        let ctx = AppCtx {
            models: &state,
            cwd: std::path::Path::new("."),
            has_session_announcements: false,
            billing_surface_visible: true,
            usage_command_visible: true,
            workflows_available: true,
            saved_workflows: &[],
            workflow_runs: &[],
            screen_mode: crate::app::ScreenMode::Fullscreen,
            current_title: None,
        };
        // The args query has a trailing space, so this is the effort phase
        // Items come out ordered xhigh to low (strongest first) per EFFORT_LEVELS
        let items = cmd.suggest_args(&ctx, "Reasoning X ").unwrap();
        assert_eq!(items.len(), 4);
        let [a, b, c, d] = items.as_slice() else {
            panic!("expected 4 items: {items:?}");
        };
        assert_eq!(a.insert_text, "Reasoning X xhigh");
        assert_eq!(b.insert_text, "Reasoning X high");
        assert_eq!(c.insert_text, "Reasoning X medium");
        assert_eq!(d.insert_text, "Reasoning X low");
        // Display is just the level so the user sees a clean column.
        assert_eq!(a.display, "xhigh");
        // match_text carries the sort-key prefix that forces the matcher's alphabetical tiebreak to render rows in EFFORT_LEVELS order
        assert!(a.match_text.starts_with("a "));
        assert!(d.match_text.starts_with("d "));
    }

    #[test]
    fn preselected_arg_targets_default_row_only_for_fresh_effort_menu() {
        let mut state = ModelState::default();
        let id = acp::ModelId::new(Arc::from("reasoning-x"));
        let info = acp::ModelInfo::new(id.clone(), "Reasoning X").meta(
            serde_json::json!({ "supportsReasoningEffort": true, "reasoningEffort": "high" })
                .as_object()
                .cloned(),
        );
        state.available.insert(id, info);

        let cmd = ModelCommand;
        let ctx = AppCtx {
            models: &state,
            cwd: std::path::Path::new("."),
            has_session_announcements: false,
            billing_surface_visible: true,
            usage_command_visible: true,
            workflows_available: true,
            saved_workflows: &[],
            workflow_runs: &[],
            screen_mode: crate::app::ScreenMode::Fullscreen,
            current_title: None,
        };
        // The preselection must name a row `suggest_args` actually builds, or the consumers fall back to row 0
        let high_row = cmd
            .suggest_args(&ctx, "Reasoning X ")
            .and_then(|items| items.get(1).map(|item| item.insert_text.clone()));
        assert_eq!(Some("Reasoning X high".to_owned()), high_row);
        assert_eq!(high_row, cmd.preselected_arg(&ctx, "Reasoning X "));
        assert_eq!(None, cmd.preselected_arg(&ctx, "Reasoning X h"));
        assert_eq!(None, cmd.preselected_arg(&ctx, ""));
    }

    #[test]
    fn partial_effort_query_still_in_effort_phase() {
        let mut state = ModelState::default();
        let (id, info) = model_with_reasoning("reasoning-x", "Reasoning X");
        state.available.insert(id, info);

        let cmd = ModelCommand;
        let ctx = AppCtx {
            models: &state,
            cwd: std::path::Path::new("."),
            has_session_announcements: false,
            billing_surface_visible: true,
            usage_command_visible: true,
            workflows_available: true,
            saved_workflows: &[],
            workflow_runs: &[],
            screen_mode: crate::app::ScreenMode::Fullscreen,
            current_title: None,
        };
        // Still in effort phase; the matcher upstream narrows to high and xhigh
        let items = cmd.suggest_args(&ctx, "Reasoning X h").unwrap();
        assert_eq!(items.len(), 4);
    }

    #[test]
    fn partial_model_query_stays_in_model_phase() {
        let mut state = ModelState::default();
        let (id, info) = model_with_reasoning("reasoning-x", "Reasoning X");
        state.available.insert(id, info);

        let cmd = ModelCommand;
        let ctx = AppCtx {
            models: &state,
            cwd: std::path::Path::new("."),
            has_session_announcements: false,
            billing_surface_visible: true,
            usage_command_visible: true,
            workflows_available: true,
            saved_workflows: &[],
            workflow_runs: &[],
            screen_mode: crate::app::ScreenMode::Fullscreen,
            current_title: None,
        };
        // No trailing space: the user is still typing the model name
        let items = cmd.suggest_args(&ctx, "Reason").unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(
            items.first().map(|item| item.insert_text.as_str()),
            Some("Reasoning X ")
        );
    }

    #[test]
    fn run_parses_model_plus_effort_when_supported() {
        let mut state = ModelState::default();
        let (id, info) = model_with_reasoning("reasoning-x", "Reasoning X");
        state.available.insert(id, info);
        let mut ctx = dummy_exec_ctx(&state);
        let result = ModelCommand.run(&mut ctx, "Reasoning X xhigh");
        match result {
            CommandResult::Action(Action::SwitchModel(ModelChoice {
                model_id, effort, ..
            })) => {
                assert_eq!(model_id.0.as_ref(), "reasoning-x");
                assert_eq!(effort, Some(ReasoningEffort::Xhigh));
            }
            other => panic!("expected SwitchModel with effort, got {other:?}"),
        }
    }

    #[test]
    fn run_rejects_unoffered_effort_with_effort_error_not_unknown_model() {
        // Regression: previously `resolve_effort_token_for` returned None and the handler fell through to `Unknown model: Reasoning X none`
        let mut state = ModelState::default();
        let (id, info) = model_with_reasoning("reasoning-x", "Reasoning X");
        state.available.insert(id, info);
        let mut ctx = dummy_exec_ctx(&state);
        let result = ModelCommand.run(&mut ctx, "Reasoning X none");
        match result {
            CommandResult::Error(msg) => {
                assert!(
                    msg.contains("unknown effort level 'none'"),
                    "expected effort error, got {msg}"
                );
                assert!(
                    msg.contains("use one of:"),
                    "expected offered levels in message, got {msg}"
                );
                assert!(
                    !msg.to_lowercase().contains("unknown model"),
                    "must not misreport as unknown model: {msg}"
                );
                let offered = msg.split_once("; ").map(|(_, r)| r).unwrap_or("");
                assert!(
                    !offered.contains("none"),
                    "must not list none as offered: {msg}"
                );
            }
            other => panic!("expected Error, got {other:?}"),
        }
    }

    #[test]
    fn run_prefers_full_multi_word_model_name_over_prefix_plus_effort() {
        // The catalog has both "open-build" (reasoning) and "open-build 4.5"
        // `/model open-build 4.5` must select the full name, not treat "4.5" as an effort on "open-build"
        let mut state = ModelState::default();
        let (short_id, short_info) = model_with_reasoning("grok", "open-build");
        let (long_id, long_info) = model_with_reasoning("deepseek-4.5", "open-build 4.5");
        state.available.insert(short_id, short_info);
        state.available.insert(long_id.clone(), long_info);
        let mut ctx = dummy_exec_ctx(&state);
        let result = ModelCommand.run(&mut ctx, "open-build 4.5");
        match result {
            CommandResult::Action(Action::SetDefaultModel(resolved_id)) => {
                assert_eq!(resolved_id, long_id);
            }
            other => panic!("expected SetDefaultModel(open-build 4.5), got {other:?}"),
        }
    }

    #[test]
    fn run_rejects_effort_for_non_reasoning_model() {
        let mut state = ModelState::default();
        let (id, info) = plain_model("deepseek-4.5", "open-build 4.5");
        state.available.insert(id, info);
        let mut ctx = dummy_exec_ctx(&state);
        let result = ModelCommand.run(&mut ctx, "open-build 4.5 high");
        // Falls through to "is the whole string a model name?", which it isn't, so we get an Unknown error
        assert!(matches!(result, CommandResult::Error(_)));
    }

    /// The bare `/model <name>` form dispatches `Action::SetDefaultModel(<ModelId>)` instead of the legacy `Action::SwitchModel { effort: None }`.
    /// The dispatcher routes it through both `Effect::SwitchModel` (session mutation) and `Effect::PersistSetting` (next-session default).
    /// The payload is the typed `acp::ModelId` (resolved at the slash boundary), not a String.
    #[test]
    fn run_bare_model_name_dispatches_set_default_model() {
        let mut state = ModelState::default();
        let (id, info) = plain_model("deepseek-4.5", "open-build 4.5");
        state.available.insert(id.clone(), info);
        let mut ctx = dummy_exec_ctx(&state);
        let result = ModelCommand.run(&mut ctx, "open-build 4.5");
        match result {
            CommandResult::Action(Action::SetDefaultModel(resolved_id)) => {
                assert_eq!(resolved_id, id);
            }
            other => panic!("expected Action::SetDefaultModel(<id>), got {other:?}"),
        }
    }

    // ---- Phase 9 plan 09-02: provider labels and qualified inserts ----

    fn plain_model_with_provider(
        id: &str,
        name: &str,
        provider: &str,
        provider_name: &str,
    ) -> (acp::ModelId, acp::ModelInfo) {
        let model_id = acp::ModelId::new(Arc::from(id));
        let info = acp::ModelInfo::new(model_id.clone(), name.to_string()).meta(
            serde_json::json!({
                "modelProvider": provider,
                "modelProviderName": provider_name,
            })
            .as_object()
            .cloned(),
        );
        (model_id, info)
    }

    #[test]
    fn picker_labels_include_the_provider() {
        let mut state = ModelState::default();
        let (id, info) = plain_model_with_provider("solo", "Solo", "pa", "Provider A");
        state.available.insert(id, info);
        let (plain_id, plain_info) = plain_model("legacy", "Legacy");
        state.available.insert(plain_id, plain_info);

        let items = build_model_items(&state);
        let solo = items
            .iter()
            .find(|i| i.match_text.contains("Solo"))
            .expect("solo row");
        assert_eq!(solo.display, "Provider A · Solo");
        assert_eq!(
            solo.insert_text, "Solo",
            "a unique display name still inserts the name"
        );
        let legacy = items
            .iter()
            .find(|i| i.match_text == "Legacy")
            .expect("legacy row");
        assert_eq!(legacy.display, "Legacy", "no provider meta, no prefix");
    }

    #[test]
    fn duplicate_display_names_insert_qualified_text() {
        let mut state = ModelState::default();
        let (id_a, info_a) = plain_model_with_provider("a-same", "Same", "pa", "Provider A");
        let (id_b, info_b) = plain_model_with_provider("b-same", "Same", "pb", "Provider B");
        state.available.insert(id_a, info_a);
        state.available.insert(id_b, info_b);

        let items = build_model_items(&state);
        assert_eq!(items.len(), 2);
        let row_a = items
            .iter()
            .find(|i| i.insert_text.contains("pa/"))
            .expect("pa row");
        let row_b = items
            .iter()
            .find(|i| i.insert_text.contains("pb/"))
            .expect("pb row");
        assert_eq!(row_a.display, "Provider A · Same");
        assert_eq!(row_a.insert_text, "pa/a-same");
        assert_eq!(row_b.insert_text, "pb/b-same");
        assert!(
            row_a.match_text.contains("Same") && row_a.match_text.contains("pa/a-same"),
            "the matcher sees both the name and the qualified form: {}",
            row_a.match_text
        );
        // The qualified insert resolves back through the picker state.
        assert_eq!(
            state.resolve_by_name_or_id(&row_a.insert_text),
            Some(acp::ModelId::new(Arc::from("a-same")))
        );
    }

    #[test]
    fn run_qualified_query_dispatches_resolved_catalog_id() {
        let mut state = ModelState::default();
        let (id_a, info_a) = plain_model_with_provider("a-same", "Same", "pa", "Provider A");
        let (id_b, info_b) = plain_model_with_provider("b-same", "Same", "pb", "Provider B");
        state.available.insert(id_a, info_a);
        state.available.insert(id_b.clone(), info_b);
        let mut ctx = dummy_exec_ctx(&state);
        match ModelCommand.run(&mut ctx, "pb/Same") {
            CommandResult::Action(Action::SetDefaultModel(resolved)) => {
                assert_eq!(resolved, id_b);
            }
            other => panic!("expected Action::SetDefaultModel(b-same), got {other:?}"),
        }
        let mut ctx = dummy_exec_ctx(&state);
        assert!(
            matches!(ModelCommand.run(&mut ctx, "Same"), CommandResult::Error(_)),
            "an ambiguous bare name must be rejected, not silently picked"
        );
    }

    /// PLAN-2: `/model Same high` with two providers sharing display name
    /// "Same" must be a hard ambiguity error, not silently pick the first row;
    /// the qualified form resolves uniquely.
    #[test]
    fn ambiguous_display_name_with_chained_args_is_rejected() {
        fn provider_model_with_reasoning(
            id: &str,
            name: &str,
            provider: &str,
            provider_name: &str,
        ) -> (acp::ModelId, acp::ModelInfo) {
            let (id, info) = plain_model_with_provider(id, name, provider, provider_name);
            let mut meta = info.meta.clone().unwrap_or_default();
            meta.insert(
                "supportsReasoningEffort".into(),
                serde_json::Value::Bool(true),
            );
            (id, info.meta(Some(meta)))
        }
        let mut state = ModelState::default();
        let (id_a, info_a) = provider_model_with_reasoning("a-same", "Same", "pa", "Provider A");
        let (id_b, info_b) = provider_model_with_reasoning("b-same", "Same", "pb", "Provider B");
        state.available.insert(id_a.clone(), info_a);
        state.available.insert(id_b, info_b);

        let mut ctx = dummy_exec_ctx(&state);
        let result = ModelCommand.run(&mut ctx, "Same high");
        assert!(
            matches!(result, CommandResult::Error(_)),
            "an ambiguous bare display name with chained args must be an error, got {result:?}"
        );

        let mut ctx = dummy_exec_ctx(&state);
        match ModelCommand.run(&mut ctx, "pa/a-same high") {
            CommandResult::Action(Action::SwitchModel(choice)) => {
                assert_eq!(choice.model_id, id_a);
                assert_eq!(choice.effort, Some(ReasoningEffort::High));
            }
            other => panic!("qualified chained query must resolve, got {other:?}"),
        }
    }

    /// PLAN-3: `/model provider-a/same` (the wire model id form) resolves to the
    /// provider's catalog key.
    #[test]
    fn run_qualified_wire_model_id_resolves_catalog_key() {
        let mut state = ModelState::default();
        let id_a = acp::ModelId::new(Arc::from("a-same"));
        let info_a = acp::ModelInfo::new(id_a.clone(), "Same A".to_string()).meta(
            serde_json::json!({
                "modelProvider": "pa",
                "modelProviderName": "Provider A",
                "modelWireId": "same",
            })
            .as_object()
            .cloned(),
        );
        let id_b = acp::ModelId::new(Arc::from("b-same"));
        let info_b = acp::ModelInfo::new(id_b.clone(), "Same B".to_string()).meta(
            serde_json::json!({
                "modelProvider": "pb",
                "modelProviderName": "Provider B",
                "modelWireId": "same",
            })
            .as_object()
            .cloned(),
        );
        state.available.insert(id_a.clone(), info_a);
        state.available.insert(id_b, info_b);
        let mut ctx = dummy_exec_ctx(&state);
        match ModelCommand.run(&mut ctx, "pa/same") {
            CommandResult::Action(Action::SetDefaultModel(resolved)) => {
                assert_eq!(resolved, id_a);
            }
            other => panic!("expected SetDefaultModel(a-same), got {other:?}"),
        }
    }

    /// Case-insensitive matching against the catalog: `/model open-build 4.5` resolves to the same `ModelId` as `/model open-build 4.5`.
    #[test]
    fn run_set_default_model_resolves_case_insensitively() {
        let mut state = ModelState::default();
        let (id, info) = plain_model("deepseek-4.5", "open-build 4.5");
        state.available.insert(id.clone(), info);
        let mut ctx = dummy_exec_ctx(&state);
        let result = ModelCommand.run(&mut ctx, "open-build 4.5");
        match result {
            CommandResult::Action(Action::SetDefaultModel(resolved_id)) => {
                assert_eq!(resolved_id, id);
            }
            other => panic!("expected Action::SetDefaultModel(<id>), got {other:?}"),
        }
    }
}
