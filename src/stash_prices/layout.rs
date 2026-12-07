use indexmap::IndexMap;
use serde::Deserialize;

#[derive(Deserialize)]
pub(super) struct Layouts {
    #[serde(rename = "ref")]
    reference: f64,
    folder: f64,
    #[serde(rename = "buttonBox")]
    button_box: f64,
    pub tabs: IndexMap<String, Tab>,
}

#[derive(Deserialize)]
pub(super) struct Tab {
    #[serde(rename = "box")]
    cell: f64,
    gap: [f64; 2],
    pub types: Vec<String>,
    buttons: Vec<Button>,
    slots: Vec<Slot>,
}

#[derive(Deserialize)]
struct Position {
    x: Option<f64>,
    y: Option<f64>,
}

#[derive(Deserialize)]
struct Button {
    #[serde(flatten)]
    position: Position,
    tab: String,
}

#[derive(Deserialize)]
struct Slot {
    #[serde(flatten)]
    position: Position,
    name: String,
    #[serde(rename = "ninjaId")]
    ninja_id: String,
}

pub(super) struct Cell<'a> {
    pub id: &'a str,
    pub origin: [f32; 2],
    pub size: f32,
}

pub(super) struct Placed<'a> {
    pub slots: Vec<Cell<'a>>,
    pub buttons: Vec<Cell<'a>>,
}

impl Layouts {
    pub fn bundled() -> Self {
        serde_json::from_str(include_str!("../../assets/stash-tabs.json"))
            .expect("bundled stash layouts are valid")
    }

    pub fn place<'a>(
        &self,
        tab: &'a Tab,
        height: f32,
        in_folder: bool,
        offset: [i32; 2],
    ) -> Placed<'a> {
        let height = f64::from(height).round().max(1.0);
        let size = (height / tab.cell).floor();
        let gap = (height * tab.gap[0] / tab.gap[1]).round();
        let folder = if in_folder { self.folder } else { 0.0 };
        let mut cursor = [0.0, 0.0];
        let mut step = |position: &Position| {
            cursor[0] = match position.x.filter(|&x| x != 0.0) {
                // The source table's x ratios are rounded to ten decimal places.
                Some(x) => ((x / self.reference * 1e10).round() / 1e10 * height).floor(),
                None => cursor[0] + size + gap,
            };
            if let Some(y) = position.y.filter(|&y| y != 0.0) {
                cursor[1] = ((y + folder) / self.reference * height).floor();
            }
            [
                cursor[0] as f32 + offset[0] as f32,
                cursor[1] as f32 + offset[1] as f32,
            ]
        };
        let buttons = tab
            .buttons
            .iter()
            .map(|button| Cell {
                id: &button.tab,
                origin: step(&button.position),
                size: (height / self.button_box).round() as f32,
            })
            .collect();
        let mut slots = IndexMap::new();
        for slot in &tab.slots {
            let cell = Cell {
                id: &slot.ninja_id,
                origin: step(&slot.position),
                size: size as f32,
            };
            slots.shift_remove(&slot.name);
            slots.insert(&slot.name, cell);
        }
        Placed {
            slots: slots.into_values().collect(),
            buttons,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_pinned_slot_coordinates_and_rounding() {
        let layouts = Layouts::bundled();
        assert_eq!(layouts.tabs.len(), 12);
        for (tab, height, folder, offset, id, origin, size) in [
            (
                "currency1",
                1440.0,
                false,
                [0, 0],
                "transmute",
                [49.0, 204.0],
                72.0,
            ),
            (
                "currency1",
                1080.0,
                true,
                [0, 0],
                "transmute",
                [36.0, 188.0],
                54.0,
            ),
            (
                "currency1",
                1080.0,
                false,
                [3, -2],
                "greater-orb-of-transmutation",
                [100.0, 151.0],
                54.0,
            ),
            (
                "currency1",
                2160.0,
                false,
                [0, 0],
                "greater-orb-of-transmutation",
                [195.0, 306.0],
                108.0,
            ),
            (
                "essences",
                1080.0,
                false,
                [0, 0],
                "lesser-essence-of-the-body",
                [47.0, 147.0],
                45.0,
            ),
        ] {
            let layout = layouts.place(&layouts.tabs[tab], height, folder, offset);
            let slot = layout.slots.iter().find(|slot| slot.id == id).unwrap();
            assert_eq!(
                (slot.origin, slot.size),
                (origin, size),
                "{tab} {id} {height}"
            );
        }

        let layout = layouts.place(&layouts.tabs["runes1"], 1080.0, false, [0, 0]);
        let buttons: Vec<_> = layout
            .buttons
            .iter()
            .map(|button| (button.id, button.origin, button.size))
            .collect();
        assert_eq!(
            buttons,
            [
                ("runes1", [182.0, 132.0], 54.0),
                ("runes2", [244.0, 132.0], 54.0),
                ("soulcores", [306.0, 132.0], 54.0),
                ("idols", [368.0, 132.0], 54.0),
            ]
        );
    }
}
