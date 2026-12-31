//! The page with the map: what the frame knows becomes the [`Facts`] of the
//! map, and an item of the map becomes a place to go to.
use super::{Facts, ItemId, Map, MapEvent};
use crate::{
    page::{self, Ask, Drawn, PageView},
    place::Place,
    settings::Tab,
    theme,
    titlebar::TitleBar,
};
use gpui_kit::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, Keystroke, Window, prelude::*, px,
};
use observation::InstanceKey;
use std::rc::Rc;

pub(crate) struct MapPage {
    facts: Rc<page::Facts>,
    pub(super) map: Entity<Map>,
    /// What the map has. The frame brings its facts for every drawing, also
    /// while the map is dragged, and arranging a long list takes time.
    given: Option<Facts>,
    /// The owner came to the page, so arrange the map anew.
    arrived: bool,
}

impl MapPage {
    pub(crate) fn new(facts: Rc<page::Facts>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let map = cx.new(|cx| Map::new(window, cx).below(px(theme::HEADER)));
        cx.observe(&map, |_, _, cx| cx.notify()).detach();
        cx.subscribe(&map, |page, _, event, cx| match event {
            MapEvent::Open(item) => page.open(item, cx),
        })
        .detach();
        Self {
            facts,
            map,
            given: None,
            arrived: false,
        }
    }

    fn open(&self, item: &ItemId, cx: &mut Context<Self>) {
        cx.emit(match item {
            ItemId::Host => Ask::Settings(Some(Tab::ThisMac)),
            ItemId::Agent(agent) => Ask::Agent(*agent),
            ItemId::Project(name) | ItemId::More(name) => Ask::Go(Place::Project(name.clone())),
            ItemId::Instance(key) | ItemId::Found(key, _) => match self.instance(key) {
                Some(place) => Ask::Go(place),
                None => return,
            },
        });
    }

    fn instance(&self, key: &InstanceKey) -> Option<Place> {
        let rows = &self.facts.instances.as_ref()?.rows;
        let row = rows.iter().find(|row| row.key() == *key)?;
        Some(Place::Instance(row.clone()))
    }
}

impl EventEmitter<Ask> for MapPage {}

impl From<&page::Facts> for Facts {
    fn from(facts: &page::Facts) -> Self {
        Self {
            observation: facts.observation.clone(),
            agents: facts.agents.clone(),
            instances: facts.instances.clone(),
            settings: facts.can.settings,
            // Only the page of an instance shows these.
            found: Vec::new(),
        }
    }
}

impl PageView for MapPage {
    fn receive(&mut self, facts: Rc<page::Facts>) {
        self.facts = facts;
    }

    fn title_bar(&mut self, _: &mut Context<Self>) -> TitleBar {
        TitleBar::new("Map")
    }

    fn draw(&mut self, _: &mut Window, cx: &mut Context<Self>) -> Drawn {
        let facts = Facts::from(&*self.facts);
        let new = !self.given.as_ref().is_some_and(|given| given.same(&facts));
        let arrived = std::mem::take(&mut self.arrived);
        let said = self.map.update(cx, |map, cx| {
            if new || map.agent_route != self.facts.agent_route {
                map.agent_route = self.facts.agent_route.clone();
                map.facts = Some(facts.clone());
            }
            if arrived {
                map.tidy(cx);
            }
            map.said()
        });
        self.given = Some(facts);
        Drawn::new(self.map.clone(), said).behind()
    }

    fn focus_handles(&self, _: &Window, cx: &App) -> Vec<FocusHandle> {
        self.map.read(cx).focus_handles()
    }

    /// The button of an open card went away with it.
    fn fallback(&self, _: &Window, cx: &App) -> Option<FocusHandle> {
        Some(self.map.focus_handle(cx))
    }

    fn opened(&mut self, _: &mut Context<Self>) {
        self.arrived = true;
    }

    /// Escape closes the open card also while the sidebar has the focus.
    fn key(&mut self, key: &Keystroke, _: &mut Window, cx: &mut Context<Self>) -> bool {
        let closes = key.key == "escape" && !key.modifiers.modified();
        self.map.update(cx, |map, cx| {
            let closes = closes && map.selected().is_some();
            if closes {
                map.select(None, cx);
            }
            closes
        })
    }

    /// Home and End go to items of the map.
    fn scrolls_itself(&self, _: &App) -> bool {
        true
    }
}

#[cfg(test)]
#[path = "page_tests.rs"]
mod tests;
