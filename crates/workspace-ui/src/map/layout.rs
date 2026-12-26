//! Where each item is. An item that has a place keeps it until it is gone or
//! the map is tidied, so nothing moves under the pointer or the reader when
//! live data changes. A new item takes a free place or one below the others.
use super::graph::{Graph, ItemId, Place};
use gpui_kit::{Bounds, Pixels, Point, Size, point, px, size};
use std::collections::{HashMap, HashSet};

/// All lengths are at 100%.
pub(super) const CARD: Size<Pixels> = size(px(172.), px(54.));
/// From the middle of one card to the middle of the next.
const ACROSS: Pixels = px(250.);
const DOWN: Pixels = px(90.);
/// The same between the cards in a frame.
const FRAME_ACROSS: Pixels = px(188.);
const FRAME_DOWN: Pixels = px(68.);
const FRAME_PADDING: Pixels = px(16.);
/// Between the blocks of two groups, beyond the usual distance.
const GROUP_GAP: Pixels = px(30.);
/// More members than this stand in rows inside a frame, with one line to all.
const COLUMN: usize = 8;
/// A column does not grow past this. The next members start another block.
const LONGEST: usize = 12;

/// Members of one group that were placed together.
#[derive(Clone, Debug)]
pub(super) struct Block {
    pub group: ItemId,
    /// The middle of the first card.
    first: Point<Pixels>,
    columns: usize,
    pub framed: bool,
    slots: Vec<Option<ItemId>>,
}

impl Block {
    fn new(group: ItemId, top: Pixels, count: usize) -> Self {
        let framed = count > COLUMN;
        let columns = match framed {
            true => ((count as f32 / 2.).sqrt().ceil() as usize).clamp(3, 8),
            false => 1,
        };
        let edge = if framed { FRAME_PADDING } else { px(0.) };
        Self {
            group,
            // The left edge of a frame is where the left edge of a card is.
            first: point(ACROSS * 2. + edge, top + edge + CARD.height / 2.),
            columns,
            framed,
            slots: Vec::new(),
        }
    }

    fn step(&self) -> Size<Pixels> {
        match self.framed {
            true => size(FRAME_ACROSS, FRAME_DOWN),
            false => size(ACROSS, DOWN),
        }
    }

    fn slot(&self, index: usize) -> Point<Pixels> {
        let (step, columns) = (self.step(), self.columns);
        let (row, column) = ((index / columns) as f32, (index % columns) as f32);
        self.first + point(step.width * column, step.height * row)
    }

    /// The cards, with the frame if there is one. As high as `count` needs.
    fn around(&self, count: usize) -> Bounds<Pixels> {
        let rows = count.div_ceil(self.columns).max(1) - 1;
        let last = self.slot(rows * self.columns + self.columns - 1);
        let edge = if self.framed { FRAME_PADDING } else { px(0.) };
        card(self.first).union(&card(last)).dilate(edge)
    }

    pub(super) fn bounds(&self) -> Bounds<Pixels> {
        self.around(self.slots.len())
    }

    /// Below the card that is here, between two rows.
    pub(super) fn lane(&self, card: Point<Pixels>) -> Pixels {
        card.y + self.step().height / 2.
    }
}

#[derive(Default)]
pub(super) struct Layout {
    places: HashMap<ItemId, Point<Pixels>>,
    sources: Vec<Option<ItemId>>,
    /// The middle of the first source.
    top_source: Pixels,
    blocks: Vec<Block>,
}

pub(super) fn card(center: Point<Pixels>) -> Bounds<Pixels> {
    Bounds::centered_at(center, CARD)
}

impl Layout {
    pub(super) fn center(&self, id: &ItemId) -> Option<Point<Pixels>> {
        self.places.get(id).copied()
    }

    pub(super) fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    pub(super) fn block(&self, member: &ItemId) -> Option<&Block> {
        let center = self.center(member)?;
        self.blocks
            .iter()
            .find(|block| block.bounds().contains(&center))
    }

    /// Everything on the map.
    pub(super) fn bounds(&self) -> Bounds<Pixels> {
        let cards = self.places.values().map(|center| card(*center));
        let blocks = self.blocks.iter().map(Block::bounds);
        cards
            .chain(blocks)
            .reduce(|all, one| all.union(&one))
            .unwrap_or_else(|| card(Point::default()))
    }

    /// Give every item a place. True if the members were all placed anew, so
    /// that the view may follow without moving anything that was seen.
    pub(super) fn arrange(&mut self, graph: &Graph) -> bool {
        self.forget(graph);
        let mut members: Vec<(&ItemId, Vec<&ItemId>)> = vec![];
        let mut groups: HashMap<&ItemId, usize> = HashMap::new();
        let mut sources = vec![];
        for item in &graph.items {
            match &item.place {
                Place::Host => {
                    self.places.insert(item.id.clone(), Point::default());
                }
                Place::Source => sources.push(&item.id),
                Place::Group => {
                    groups.insert(&item.id, members.len());
                    members.push((&item.id, vec![]));
                }
                Place::Member(group) => {
                    let new = !self.places.contains_key(&item.id);
                    if let Some(group) = groups.get(group).filter(|_| new) {
                        members[*group].1.push(&item.id);
                    }
                }
                Place::Inside(_) => {}
            }
        }
        self.place_sources(&sources);
        let anew = self.blocks.is_empty() && !members.is_empty();
        match anew {
            true => self.place_all(members),
            false => {
                for (group, new) in members {
                    self.add(group, new);
                }
            }
        }
        self.place_inside(graph);
        anew
    }

    /// Free the places of what is gone.
    fn forget(&mut self, graph: &Graph) {
        let present: HashSet<_> = graph.items.iter().map(|item| &item.id).collect();
        self.places.retain(|id, _| present.contains(id));
        let blocks = self.blocks.iter_mut().map(|block| &mut block.slots);
        for slots in blocks.chain([&mut self.sources]) {
            for slot in slots.iter_mut() {
                if slot.as_ref().is_some_and(|id| !present.contains(id)) {
                    *slot = None;
                }
            }
            while matches!(slots.last(), Some(None)) {
                slots.pop();
            }
        }
        self.blocks.retain(|block| present.contains(&block.group));
    }

    fn place_sources(&mut self, sources: &[&ItemId]) {
        if self.sources.is_empty() {
            self.top_source = DOWN * -(sources.len().saturating_sub(1) as f32 / 2.);
        }
        for id in sources {
            if self.places.contains_key(id) {
                continue;
            }
            let slot = take(&mut self.sources, id);
            let y = self.top_source + DOWN * slot as f32;
            self.places.insert((*id).clone(), point(-ACROSS, y));
        }
    }

    /// The first time, around the host.
    fn place_all(&mut self, groups: Vec<(&ItemId, Vec<&ItemId>)>) {
        let mut top = px(0.);
        let mut blocks = vec![];
        for (group, members) in groups {
            let block = Block::new(group.clone(), top, members.len());
            top = block.around(members.len()).bottom() + DOWN - CARD.height + GROUP_GAP;
            blocks.push((block, members));
        }
        let height = top - (DOWN - CARD.height + GROUP_GAP);
        for (mut block, members) in blocks {
            block.first.y -= height / 2.;
            let middle = block.around(members.len()).center().y;
            let group = block.group.clone();
            self.places.insert(group, point(ACROSS, middle));
            self.fill(block, members);
        }
    }

    fn fill(&mut self, mut block: Block, members: Vec<&ItemId>) {
        for id in members {
            let slot = take(&mut block.slots, id);
            self.places.insert(id.clone(), block.slot(slot));
        }
        self.blocks.push(block);
    }

    fn add(&mut self, group: &ItemId, members: Vec<&ItemId>) {
        let known = self.places.contains_key(group);
        let mut left = vec![];
        for id in members {
            if !self.add_to_block(group, id) {
                left.push(id);
            }
        }
        if left.is_empty() && known {
            return;
        }
        let top = self.below() + DOWN - CARD.height + GROUP_GAP;
        let block = Block::new(group.clone(), top, left.len());
        if !known {
            let middle = block.around(left.len()).center().y;
            self.places.insert(group.clone(), point(ACROSS, middle));
        }
        self.fill(block, left);
    }

    fn found(&self) -> impl Iterator<Item = Bounds<Pixels>> {
        let found = self.places.iter();
        found
            .filter(|(id, _)| matches!(id, ItemId::Found(..)))
            .map(|(_, center)| card(*center))
    }

    /// The bottom of the instances and what is inside them.
    fn below(&self) -> Pixels {
        let blocks = self.blocks.iter().map(Block::bounds);
        let bottoms = blocks.chain(self.found()).map(|bounds| bounds.bottom());
        bottoms.reduce(Pixels::max).unwrap_or_default()
    }

    /// A free place in a block of the group, or the next one if nothing is
    /// below that block.
    fn add_to_block(&mut self, group: &ItemId, id: &ItemId) -> bool {
        let found: Vec<_> = self.found().collect();
        let bottoms = self.blocks.iter().map(|block| block.bounds().bottom());
        let bottom = bottoms.reduce(Pixels::max).unwrap_or_default();
        for block in self.blocks.iter_mut().filter(|b| b.group == *group) {
            let free = block.slots.iter().any(Option::is_none);
            let room = block.slots.len() % block.columns != 0;
            let last = block.bounds().bottom() >= bottom;
            let short = block.framed || block.slots.len() < LONGEST;
            let taller = block.around(block.slots.len() + 1);
            let clear = !found.iter().any(|other| other.intersects(&taller));
            if free || room || (last && short && clear) {
                let slot = take(&mut block.slots, id);
                self.places.insert(id.clone(), block.slot(slot));
                return true;
            }
        }
        false
    }

    /// Beside the block of the member, as near to its row as there is room.
    fn place_inside(&mut self, graph: &Graph) {
        for item in &graph.items {
            let Place::Inside(member) = &item.place else {
                continue;
            };
            if self.places.contains_key(&item.id) {
                continue;
            }
            let (Some(center), Some(block)) = (self.center(member), self.block(member)) else {
                continue;
            };
            let x = block.bounds().right() + ACROSS - CARD.width / 2.;
            let taken: Vec<_> = self
                .blocks
                .iter()
                .map(Block::bounds)
                .chain(self.found())
                .collect();
            let apart = (DOWN - CARD.height) / 2.;
            let free = |y: Pixels| {
                let place = card(point(x, y)).dilate(apart);
                !taken.iter().any(|other| other.intersects(&place))
            };
            // Half steps let two agents stand evenly around their instance.
            let y = (0..)
                .flat_map(|step| [step as f32, -(step as f32)])
                .map(|step| center.y + DOWN * step / 2.)
                .find(|y| free(*y))
                .expect("there is room below everything");
            self.places.insert(item.id.clone(), point(x, y));
        }
    }
}

/// Put the item in the first free slot.
fn take(slots: &mut Vec<Option<ItemId>>, id: &ItemId) -> usize {
    let slot = slots
        .iter()
        .position(Option::is_none)
        .unwrap_or(slots.len());
    match slots.get_mut(slot) {
        Some(free) => *free = Some(id.clone()),
        None => slots.push(Some(id.clone())),
    }
    slot
}
