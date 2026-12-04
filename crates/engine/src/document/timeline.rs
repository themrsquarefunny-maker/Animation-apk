//! The layers as a timeline: a track's drawings, each held until the next.

use super::{Document, Layer, LayerId, LayerKind};

/// What deleting a drawing did, or asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Removal {
    Removed(LayerId),
    /// A row's only drawing: wipe it instead.
    Clear(LayerId),
}

impl Document {
    /// Whether the animation is a timeline (not pages).
    pub fn timeline_on(&self) -> bool {
        self.animation.as_ref().is_some_and(|a| !a.pages)
    }

    fn is_track(&self, id: LayerId) -> bool {
        self.layer(id).is_some_and(|l| l.track && l.kind == LayerKind::Group)
    }

    /// The track holding drawing `id`.
    pub fn track_of(&self, id: LayerId) -> Option<LayerId> {
        self.group_of(id).filter(|g| self.is_track(*g))
    }

    pub fn row_of(&self, id: LayerId) -> LayerId {
        self.track_of(id).unwrap_or(id)
    }

    /// A row's (start, drawing) pairs by start; a folder has none.
    pub fn drawings(&self, row: LayerId) -> Vec<(u32, LayerId)> {
        if !self.is_track(row) {
            let paint = self.layer(row).is_some_and(|l| l.kind == LayerKind::Paint);
            return if paint { vec![(0, row)] } else { Vec::new() };
        }
        let mut all: Vec<(u32, LayerId)> =
            self.members(Some(row)).into_iter().filter_map(|id| Some((self.layer(id)?.start, id))).collect();
        all.sort_unstable();
        all
    }

    /// The drawing `row` shows at `frame`.
    pub fn drawing_at(&self, row: LayerId, frame: u32) -> Option<LayerId> {
        self.drawings(row).iter().rev().find(|(start, _)| *start <= frame).map(|(_, id)| *id)
    }

    pub fn timeline_length(&self) -> u32 {
        let set = self.animation.as_ref().map_or(0, |a| a.length);
        let drawn = self.layers.iter().filter(|l| self.track_of(l.id).is_some()).map(|l| l.start.saturating_add(1)).max();
        set.max(drawn.unwrap_or(0)).max(1)
    }

    fn playhead(&self) -> u32 {
        self.animation.as_ref().map_or(0, |a| a.frame)
    }

    /// Moves the playhead: each track shows its drawing there.
    pub fn seek(&mut self, frame: u32) {
        let frame = frame.min(self.timeline_length() - 1);
        if let Some(a) = self.animation.as_mut() {
            a.frame = frame;
        }
        let tracks: Vec<LayerId> = self.layers.iter().map(|l| l.id).filter(|id| self.is_track(*id)).collect();
        let current = self.row_of(self.current);
        for track in tracks {
            let shown = self.drawing_at(track, frame);
            for (_, id) in self.drawings(track) {
                self.set_visible(id, Some(id) == shown);
            }
            if track == current {
                self.current = shown.unwrap_or(track);
            }
        }
    }

    pub fn can_animate(&self, row: LayerId) -> bool {
        self.is_track(row)
            || self.track_of(row).is_none()
                && self.mask_of(row).is_none()
                && self.layer(row).is_some_and(|l| {
                    l.kind == LayerKind::Paint
                        && !l.clipped
                        && l.text.is_none()
                        && l.filter.is_none()
                        && l.plugin.is_none()
                })
    }

    /// `row` as a track: a plain layer becomes its first drawing.
    fn make_track(&mut self, row: LayerId) -> Option<LayerId> {
        if self.is_track(row) {
            return Some(row);
        }
        if !self.can_animate(row) {
            return None;
        }
        let at = self.index_of(row)?;
        let id = self.new_id();
        let drawing = self.layer_mut(row)?;
        let mut track = Layer::plain(id, LayerKind::Group, drawing.name.clone(), drawing.parent);
        track.track = true;
        track.visible = std::mem::replace(&mut drawing.visible, true);
        track.opacity = std::mem::replace(&mut drawing.opacity, 1.0);
        track.blend = std::mem::take(&mut drawing.blend);
        track.locked = std::mem::take(&mut drawing.locked);
        track.onion = std::mem::take(&mut drawing.onion);
        drawing.parent = Some(id);
        drawing.start = 0;
        self.layers.insert(at + 1, track);
        if self.solo == Some(row) {
            self.solo = Some(id);
        }
        Some(id)
    }

    /// A new blank drawing from `frame` on, shown and current.
    pub fn add_drawing(&mut self, row: LayerId, frame: u32) -> Option<LayerId> {
        let row = self.row_of(row);
        if !self.can_animate(row) || self.drawings(row).iter().any(|(s, _)| *s == frame) || !self.has_room(1) {
            return None;
        }
        let track = self.make_track(row)?;
        let (_, first) = *self.drawings(track).first()?;
        let alpha_lock = self.layer(first)?.alpha_lock;
        let mut drawing = self.blank(LayerKind::Paint, self.layer(track)?.name.clone(), Some(track));
        drawing.start = frame;
        drawing.alpha_lock = alpha_lock;
        let id = drawing.id;
        let at = self.index_of(track)?;
        self.layers.insert(at, drawing);
        self.seek(frame);
        self.current = id;
        Some(id)
    }

    /// Takes away the drawing `row` shows at `frame`.
    pub fn delete_drawing(&mut self, row: LayerId, frame: u32) -> Option<Removal> {
        let row = self.row_of(row);
        let id = self.drawing_at(row, frame)?;
        if self.drawings(row).len() == 1 {
            return Some(Removal::Clear(id));
        }
        self.remove_drawing(row, id);
        self.seek(self.playhead());
        Some(Removal::Removed(id))
    }

    fn remove_drawing(&mut self, track: LayerId, id: LayerId) {
        if self.current == id {
            self.current = track;
        }
        self.layers.retain(|l| l.id != id && !(l.kind == LayerKind::Mask && l.parent == Some(id)));
    }

    /// Moves the drawing starting at `from` to a free `to`.
    pub fn move_drawing(&mut self, row: LayerId, from: u32, to: u32) -> bool {
        let row = self.row_of(row);
        let drawings = self.drawings(row);
        let Some(&(_, id)) = drawings.iter().find(|(s, _)| *s == from) else { return false };
        if drawings.iter().any(|(s, _)| *s == to) || self.make_track(row).is_none() {
            return false;
        }
        if let Some(l) = self.layer_mut(id) {
            l.start = to;
        }
        self.seek(self.playhead());
        true
    }

    /// Puts a damaged file's tracks right.
    pub(super) fn repair_tracks(&mut self) {
        let groups: Vec<LayerId> = self.layers.iter().filter(|l| l.track).map(|l| l.id).collect();
        for l in &mut self.layers {
            l.track &= l.kind == LayerKind::Group;
        }
        for track in groups {
            let outer = self.group_of(track);
            for id in self.members(Some(track)) {
                if let Some(l) = self.layer_mut(id).filter(|l| l.kind == LayerKind::Group) {
                    l.parent = outer;
                }
            }
            let mut next = 0;
            for (start, id) in self.drawings(track) {
                let start = start.max(next);
                next = start.saturating_add(1);
                if let Some(l) = self.layer_mut(id) {
                    l.start = start;
                }
            }
            if self.members(Some(track)).is_empty()
                && let Some(l) = self.layer_mut(track)
            {
                l.track = false;
            }
        }
        self.tidy();
        if self.timeline_on() {
            self.seek(self.playhead());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animation::Animation;

    fn animated() -> (Document, LayerId) {
        let mut d = Document::new(10, 10);
        d.animation = Some(Animation::default());
        let a = d.current();
        (d, a)
    }

    #[test]
    fn a_drawing_holds_until_the_next() {
        let (mut d, a) = animated();
        let second = d.add_drawing(a, 5).unwrap();
        let row = d.row_of(second);
        assert_ne!(row, a);
        assert_eq!(d.drawings(row), vec![(0, a), (5, second)]);
        assert_eq!(d.drawing_at(row, 4), Some(a));
        assert_eq!(d.drawing_at(row, 5), Some(second));
        assert_eq!(d.timeline_length(), 6);
        d.seek(2);
        assert!(d.layer(a).unwrap().visible && !d.layer(second).unwrap().visible);
        assert_eq!(d.current(), a);
    }

    #[test]
    fn nothing_shows_before_the_first_drawing() {
        let (mut d, a) = animated();
        assert!(d.move_drawing(a, 0, 2));
        let row = d.row_of(a);
        d.seek(1);
        assert_eq!(d.drawing_at(row, 1), None);
        assert_eq!(d.current(), row);
        assert!(!d.layer(a).unwrap().visible);
    }

    #[test]
    fn the_only_drawing_is_cleared_not_removed() {
        let (mut d, a) = animated();
        assert_eq!(d.delete_drawing(a, 0), Some(Removal::Clear(a)));
        let b = d.add_drawing(a, 3).unwrap();
        let row = d.row_of(b);
        assert_eq!(d.delete_drawing(row, 0), Some(Removal::Removed(a)));
        assert_eq!(d.delete_drawing(row, 3), Some(Removal::Clear(b)));
    }

    #[test]
    fn a_layer_that_cannot_animate_or_has_no_room_is_left_alone() {
        let (mut d, a) = animated();
        d.add_mask(a).unwrap();
        let before = d.clone();
        assert!(!d.can_animate(a));
        assert_eq!(d.add_drawing(a, 1), None);
        assert_eq!(d, before);
        let (mut d, a) = animated();
        while d.has_room(1) {
            d.add_layer();
        }
        let before = d.clone();
        assert_eq!(d.add_drawing(a, 1), None);
        assert_eq!(d, before);
    }

    #[test]
    fn an_old_animation_opens_as_plain_layers() {
        let mut d = Document::new(10, 10);
        let a = d.current();
        let b = d.add_layer();
        let group = d.combine_down(b).unwrap();
        d.set_visible(a, false);
        d.animation = Some(Animation { holds: vec![(group, 3)], ..Animation::default() });
        let mut json = serde_json::to_value(&d).unwrap();
        for l in json["layers"].as_array_mut().unwrap() {
            let l = l.as_object_mut().unwrap();
            l.remove("track");
            l.remove("start");
            l.remove("onion");
        }
        let opened = serde_json::from_value::<Document>(json).unwrap().repaired();
        assert!(opened.layers().iter().all(|l| !l.track));
        assert!(!opened.layer(a).unwrap().visible);
        assert!(opened.layer(b).unwrap().visible);
    }

    #[test]
    fn a_damaged_track_is_repaired() {
        let (mut d, a) = animated();
        let b = d.add_drawing(a, 3).unwrap();
        let row = d.row_of(b);
        d.layer_mut(a).unwrap().start = 3;
        let top = d.add_layer();
        d.layer_mut(top).unwrap().start = 7;
        d.layer_mut(top).unwrap().visible = true;
        let empty = d.add_layer();
        let empty = d.combine_down(empty).unwrap();
        for id in d.contents(empty) {
            d.layer_mut(id).unwrap().parent = None;
        }
        d.layer_mut(empty).unwrap().track = true;
        let d = d.repaired();
        assert_eq!(d.drawings(row).iter().map(|(s, _)| *s).collect::<Vec<_>>(), vec![3, 4]);
        assert!(!d.layer(empty).unwrap().track);
        assert!(d.layer(top).unwrap().visible);
    }
}
