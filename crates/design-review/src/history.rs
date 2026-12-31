//! History, with invented requests for projects and containers. Only the
//! operator sees the amounts when a refusal includes both readings.
use crate::sample::{self, Scenario};
use gpui_kit::{AnyView, App, Window, prelude::*};
use observation::{AccessSource, pairing::Agent};
use std::time::Duration;
use workspace_ui::Workspace;

const SCENES: [(&str, &str); 5] = [
    ("ActionsRefused", ""),
    ("ActionsWithoutAmounts", ""),
    ("ActionsMissing", ""),
    ("ActionsNewer", ""),
    ("ActionsMany", ""),
];

pub fn scene(index: usize) -> Option<(&'static str, &'static str)> {
    SCENES.get(index).copied()
}

pub fn show(index: usize, window: &mut Window, cx: &mut App) -> AnyView {
    let (scene, _) = scene(index).expect("a scene");
    let mut update = sample::sample(Scenario::Healthy);
    let mut gateway = sample::history(50);
    gateway.source = AccessSource::Live;
    update.access = Some(gateway);
    let at = |hour: u64, minute: u64, second: u64| {
        sample::clock() - Duration::from_secs(10 * 3600 + 15 * 60)
            + Duration::from_secs(hour * 3600 + minute * 60 + second)
    };
    let claude = Agent::ClaudeCode;
    let codex = Agent::Codex;
    let request = Workspace::agent_request;
    let yesterday = Duration::from_secs(86400);
    let amounts = (scene != "ActionsWithoutAmounts").then_some((4, 2));
    let mut rows = vec![
        request(
            "ex_807",
            claude,
            at(10, 47, 13),
            "Create web-preview in shop",
        )
        .approved(at(10, 47, 32)),
        request("ex_806", codex, at(10, 45, 46), "Open ci again")
            .failed_after_approval(at(10, 46, 27)),
        request(
            "ex_5b11c2",
            claude,
            at(10, 41, 12),
            "Create load-test in shop",
        )
        .refused(amounts),
        request("ex_804", codex, at(10, 38, 23), "Join shop").blocked(at(10, 38, 23)),
        request("ex_803", claude, at(10, 32, 14), "Open docs")
            .completed_after_approval(at(10, 32, 42)),
        request("ex_802", claude, at(10, 21, 3), "Create postgres in shop")
            .completed_after_approval(at(10, 21, 58)),
        request("ex_801", codex, at(10, 4, 15), "Create dev-box in ci").denied(at(10, 4, 28)),
        request("ex_800", claude, at(9, 53, 12), "Create docs-site in docs").expired(at(9, 58, 12)),
        request(
            "ex_799",
            claude,
            at(18, 3, 0) - yesterday,
            "Open a project for the folder notes",
        )
        .denied(at(18, 4, 0) - yesterday),
        request("ex_798", codex, at(17, 20, 0) - yesterday, "Open shop")
            .completed_after_approval(at(17, 20, 55) - yesterday),
    ];
    let mut selected = "ex_5b11c2";
    if scene == "ActionsMissing" {
        selected = "ex_797";
        rows.insert(
            2,
            // Deny one minute before the one-day deadline. A shorter wait
            // can put both steps on the same local day outside UTC.
            request(selected, codex, at(10, 45, 0) - yesterday, "Open ci")
                .denied(at(10, 44, 0))
                .gap_before(),
        );
    }
    if scene == "ActionsMany" {
        rows.extend((rows.len()..50_000).map(|i| {
            let when = at(17, 0, 0) - yesterday - Duration::from_secs(i as u64);
            request(
                &format!("sample-action-{i}"),
                claude,
                when,
                &format!("Create test-{i} in ci"),
            )
            .blocked(when)
        }));
    }
    let more = (scene == "ActionsNewer")
        .then(|| request("ex_808", codex, at(10, 48, 0), "Join ci").denied(at(10, 48, 11)));
    cx.new(|cx| {
        let mut view = Workspace::new(update.observation.clone(), window, cx);
        view.embed();
        view.use_clock(now);
        view.bind(window, cx, |_, _| {});
        view.offer_instances(|| {}, |_| {}, cx);
        view.rehearse_history(update, rows, Some(selected), more, window, cx);
        view
    })
    .into()
}

fn now() -> std::time::SystemTime {
    sample::clock() + Duration::from_secs(34 * 60)
}
