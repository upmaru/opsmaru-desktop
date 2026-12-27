//! Agents: who has access, as Macus reported it last. Access changes on the
//! page that connects an agent, in the main window. Nothing is asked here.
use super::*;
use crate::{
    access::{agent_name, day, earlier, standing, trouble},
    ready::Known,
};
use jiff::tz::TimeZone;
use observation::pairing::Standing;

const IDS: [&str; 3] = ["agent-claude-code", "agent-codex", "agent-other"];
const BUTTONS: [&str; 3] = ["manage-claude-code", "manage-codex", "manage-other"];

impl Settings {
    pub(super) fn agents(
        &self,
        entity: &Entity<Workspace>,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let workspace = entity.read(cx);
        let known = workspace.agents(cx).cloned().unwrap_or_default();
        let now = (workspace.clock)();
        let rows = Agent::ALL.map(|agent| {
            let i = agent as usize;
            let row = Row::new(IDS[i], agent_name(agent));
            let row = match &known {
                Known::Grants(grants) => {
                    let held = grants.standing(agent, now);
                    let end = match held {
                        Standing::HasAccess { expires, .. } => day(expires, TimeZone::system()),
                        _ => None,
                    };
                    let row = row.note(match end {
                        Some(end) => format!("{}. Access ends {end}.", standing(held)),
                        None => format!("{}.", standing(held)),
                    });
                    match earlier(held) {
                        Some(works) => row.strong(works),
                        None => row,
                    }
                }
                Known::Reading | Known::Not(_) => row.note("Access not known."),
            };
            // Without access there is nothing to manage. Both open the page
            // that has every choice for this agent.
            let none = matches!(&known, Known::Grants(grants)
                if matches!(grants.standing(agent, now), Standing::NoAccess | Standing::Ended));
            let (label, verb) = match none {
                true => ("Connect…", "Connect"),
                false => ("Manage…", "Manage"),
            };
            let focus = &self.manage[i];
            let manage = Action::new(BUTTONS[i], label, focus)
                .name(format!("{verb} {}", agent_name(agent)))
                .on_press(cx.listener(move |this, _, window, cx| {
                    in_main(&this.workspace, window, cx, move |view, window, cx| {
                        view.manage_agent(agent, window, cx)
                    })
                }));
            row.side(self.button(manage, focus))
        });
        let connect = Action::new("connect-agent", "Connect an Agent…", &self.connect_agent)
            .on_press(cx.listener(|this, _, window, cx| {
                in_main(&this.workspace, window, cx, |view, window, cx| {
                    view.connect_agent(window, cx)
                })
            }));
        let connect = Row::new("connect-another", "An agent on this Mac")
            .note("Claude Code, Codex or any other MCP client")
            .side(self.button(connect, &self.connect_agent));
        let note = match known {
            Known::Reading => {
                "Macus has not said yet which agents have access. Manage… asks now, in the main window."
            }
            Known::Grants(_) => {
                "This is the last answer from Macus. Each button checks again. You change or remove access in the main window."
            }
            Known::Not(why) => trouble(why),
        };
        vec![
            group("Access", rows, p),
            footnote("agents-note", note, p),
            group("Connect", [connect], p),
        ]
    }
}
