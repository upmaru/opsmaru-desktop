//! The workspace in each invented desktop theme.
use super::{Choice, SIZES, Stage, omacus, palettes::THEMES, sample};
use gpui_kit::PlatformTextSystem;
use observation::Update;
use std::{path::Path, sync::Arc};
use workspace_ui::theme;

/// Every desktop theme on what the window shows now. The other frames have the
/// built-in themes.
fn save(stage: &mut Stage, out: &Path, name: &str) {
    for (label, theme) in &THEMES[1..] {
        stage.app.update(|cx| theme::supply(cx, *theme));
        stage.save_as(Choice::System, out.join(format!("{name}-{label}.png")));
    }
}

/// Now in every situation, the states of Macus on the page that shows them, and
/// the parts that only some pages have: a focus ring, fields and selected rows.
pub fn render(out: &Path, text: &Arc<dyn PlatformTextSystem>) {
    let wide = SIZES[1];
    let open = |size, first| {
        let mut stage = Stage::open(text.clone(), size, first, None);
        stage.press("");
        stage
    };
    let first = || omacus::sample(omacus::Scenario::Ready);
    let mut stage = open(wide, first());
    for (name, scenario) in omacus::SCENARIOS {
        stage.receive(omacus::sample(scenario));
        stage.press("");
        save(&mut stage, out, &format!("Omacus-{name}-{}", wide.0));
    }
    // The folded sidebar marks the open page with an outline only.
    let mut stage = open((480, 320), first());
    save(&mut stage, out, "Omacus-Ready-480");

    use sample::{Scenario, Scene, sample as macus};
    let mut stage = open(wide, macus(Scenario::Healthy));
    let states = || sample::SCENARIOS.into_iter();
    for (name, scenario) in states().filter(|(_, s)| !s.list_only()) {
        stage.receive(macus(scenario));
        stage.press("");
        save(&mut stage, out, &format!("{name}-overview-{}", wide.0));
    }
    stage.receive(macus(Scenario::Healthy));
    stage.press("down");
    for (name, scenario) in states().filter(|(_, s)| s.list_only()) {
        stage.receive(macus(scenario));
        stage.press("");
        save(&mut stage, out, &format!("{name}-instances-{}", wide.0));
    }
    // The selected row of a running container, then a process of it with hidden
    // values.
    let rows = sample::instance_rows();
    let row = rows
        .iter()
        .position(|row| row.project == "default" && row.name == "sample-web")
        .unwrap();
    stage.receive(macus(Scenario::Healthy));
    stage.press("tab tab tab");
    for _ in 0..=row {
        stage.press("down");
    }
    save(&mut stage, out, &format!("Instance-selected-{}", wide.0));
    stage.press("enter");
    stage.receive(Update {
        opened: Some(sample::opened(Scene::Live, &rows[row].key())),
        ..macus(Scenario::Healthy)
    });
    // Past the tabs and the two actions to the table.
    stage.press("tab tab tab tab down down down down down down down");
    save(&mut stage, out, &format!("Instance-details-{}", wide.0));

    let mut stage = open(wide, macus(Scenario::Healthy));
    stage.press("down down down");
    stage.receive(Update {
        access: Some(observation::Access {
            source: sample::source(Scenario::Healthy),
            ..sample::history(1000)
        }),
        ..macus(Scenario::Healthy)
    });
    stage.press("p o s t down");
    save(&mut stage, out, &format!("Healthy-history-{}", wide.0));
}
