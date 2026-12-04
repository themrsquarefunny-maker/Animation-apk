//! The layers × frames grid: what the timeline shows and does.

use procraft_engine::document::{Document, LayerId, LayerKind, Removal};

use crate::{CanvasSession, State};

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct TimelineDrawing {
    pub start: u32,
    pub layer: u64,
    /// Nothing is painted on it.
    pub blank: bool,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct TimelineRow {
    pub id: u64,
    pub name: String,
    /// How many folders it is inside.
    pub depth: u32,
    pub folder: bool,
    pub visible: bool,
    pub locked: bool,
    pub alpha_lock: bool,
    pub onion: bool,
    pub current: bool,
    pub animatable: bool,
    pub drawings: Vec<TimelineDrawing>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct TimelineState {
    pub frame: u32,
    pub length: u32,
    pub auto_key: bool,
    /// Top first, a folder's members after it.
    pub rows: Vec<TimelineRow>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum DrawingAdded {
    Done,
    NoRoom,
    Taken,
    CannotAnimate,
}

#[uniffi::export]
impl CanvasSession {
    /// The grid, while the animation is a timeline.
    pub fn timeline(&self) -> Option<TimelineState> {
        let mut guard = self.shared.lock();
        let st = &mut *guard;
        if !st.doc.timeline_on() {
            return None;
        }
        st.finish_stroke();
        st.settle();
        st.flush();
        let mut rows = Vec::new();
        add_rows(&st.doc, None, 0, &mut rows);
        let ids: Vec<LayerId> =
            rows.iter().flat_map(|r| &r.drawings).map(|d| LayerId(d.layer)).collect();
        if let (Some(canvas), Some(gpu)) = (st.canvas.as_ref(), st.gpu.as_ref()) {
            let blank: Vec<bool> =
                canvas.painted_boxes_or_why(gpu, &ids).into_iter().map(|b| matches!(b, Ok(None))).collect();
            for (d, blank) in rows.iter_mut().flat_map(|r| &mut r.drawings).zip(blank) {
                d.blank = blank;
            }
        }
        let a = st.doc.animation.as_ref()?;
        Some(TimelineState { frame: a.frame, length: st.doc.timeline_length(), auto_key: a.auto_key, rows })
    }

    /// Moves the playhead; not an undo step.
    pub fn timeline_seek(&self, frame: u32) {
        let mut guard = self.shared.lock();
        let st = &mut *guard;
        if st.doc.timeline_on() {
            seek(st, frame);
            self.shared.frame(st);
        }
    }

    /// Chooses `row` at `frame`; not an undo step.
    pub fn timeline_select(&self, row: u64, frame: u32) {
        let mut guard = self.shared.lock();
        let st = &mut *guard;
        if st.doc.timeline_on() {
            st.doc.clear_picks();
            seek(st, frame);
            st.doc.set_current(LayerId(row));
            self.shared.frame(st);
        }
    }

    /// A drawing from `frame` on; `copy` starts it as the one held there.
    pub fn timeline_new_drawing(&self, row: u64, frame: u32, copy: bool) -> DrawingAdded {
        let mut guard = self.shared.lock();
        let st = &mut *guard;
        let added = add_drawing(st, LayerId(row), frame, copy);
        self.shared.frame(st);
        added
    }

    pub fn timeline_delete_drawing(&self, row: u64, frame: u32) -> bool {
        let mut wipe = None;
        let removed = self
            .change("delete drawing", |d| match d.delete_drawing(LayerId(row), frame)? {
                Removal::Removed(_) => Some(()),
                Removal::Clear(id) => {
                    wipe = Some(id);
                    None
                }
            })
            .is_some();
        if let Some(id) = wipe {
            self.shared.lock().doc.set_current(id);
            self.clear_layer();
        }
        removed || wipe.is_some()
    }

    pub fn timeline_move_drawing(&self, row: u64, from: u32, to: u32) -> bool {
        self.change("move drawing", |d| d.move_drawing(LayerId(row), from, to).then_some(())).is_some()
    }

    pub fn timeline_insert_frame(&self, at: u32) {
        self.change("insert frame", |d| {
            d.insert_frame(at);
            Some(())
        });
    }

    pub fn timeline_remove_frame(&self, at: u32) -> bool {
        self.change("remove frame", |d| d.remove_frame(at).then_some(())).is_some()
    }

    pub fn timeline_set_length(&self, frames: u32) {
        self.change("timeline length", |d| {
            d.set_length(frames);
            Some(())
        });
    }

    pub fn timeline_set_auto_key(&self, on: bool) {
        self.change("auto-key", |d| d.animation.as_mut().map(|a| a.auto_key = on));
    }

    pub fn timeline_set_row_onion(&self, row: u64, on: bool) {
        self.change("onion skin", |d| d.set_row_onion(LayerId(row), on).then_some(()));
    }

    pub fn timeline_set_row_alpha_lock(&self, row: u64, on: bool) {
        self.change("alpha lock", |d| d.set_row_alpha_lock(LayerId(row), on).then_some(()));
    }
}

fn add_rows(doc: &Document, folder: Option<LayerId>, depth: u32, rows: &mut Vec<TimelineRow>) {
    let current = doc.row_of(doc.current());
    for id in doc.members(folder).into_iter().rev() {
        let Some(l) = doc.layer(id) else { continue };
        let is_folder = l.kind == LayerKind::Group && !l.track;
        let drawings = doc.drawings(id);
        let alpha_lock = drawings.first().and_then(|(_, d)| doc.layer(*d)).is_some_and(|d| d.alpha_lock);
        rows.push(TimelineRow {
            id: id.0,
            name: l.name.clone(),
            depth,
            folder: is_folder,
            visible: l.visible,
            locked: l.locked,
            alpha_lock,
            onion: l.onion,
            current: id == current,
            animatable: doc.can_animate(id),
            drawings: drawings
                .into_iter()
                .map(|(start, d)| TimelineDrawing { start, layer: d.0, blank: false })
                .collect(),
        });
        if is_folder {
            add_rows(doc, Some(id), depth + 1, rows);
        }
    }
}

fn seek(st: &mut State, frame: u32) {
    st.finish_stroke();
    st.settle();
    st.doc.seek(frame);
    if let Some(canvas) = st.canvas.as_mut() {
        canvas.invalidate();
    }
    st.revision += 1;
}

/// One undo step adding a drawing.
fn add_drawing(st: &mut State, row: LayerId, frame: u32, copy: bool) -> DrawingAdded {
    st.finish_stroke();
    st.settle();
    let row = st.doc.row_of(row);
    if !st.doc.timeline_on() || !st.doc.can_animate(row) {
        return DrawingAdded::CannotAnimate;
    }
    if st.doc.drawings(row).iter().any(|(s, _)| *s == frame) {
        return DrawingAdded::Taken;
    }
    let from = st.doc.drawing_at(row, frame).filter(|_| copy);
    let before = st.doc.clone();
    let Some(made) = st.doc.add_drawing(row, frame) else { return DrawingAdded::NoRoom };
    if let Some(canvas) = st.canvas.as_mut() {
        canvas.name_next_step("new drawing");
        match from {
            Some(from) => canvas.duplicate_layers(vec![(from, made)], before),
            None => canvas.record_document(before),
        }
    } else if let Some(from) = from {
        let pixels = st.pending_pixels.iter().find(|(at, _)| *at == from).map(|(_, p)| (made, p.clone()));
        st.pending_pixels.extend(pixels);
    }
    st.revision += 1;
    DrawingAdded::Done
}

/// The drawing a stroke needs at the playhead, made first.
pub(crate) fn key_for_paint(st: &mut State) {
    if !st.doc.timeline_on() {
        return;
    }
    let (frame, auto_key) = st.doc.animation.as_ref().map_or((0, false), |a| (a.frame, a.auto_key));
    let current = st.doc.current();
    let row = st.doc.row_of(current);
    if !st.doc.layer(row).is_some_and(|l| l.track && l.visible && !l.locked) {
        return;
    }
    match st.doc.drawing_at(row, frame) {
        None => add_drawing(st, row, frame, false),
        Some(_) if auto_key => add_drawing(st, row, frame, true),
        Some(_) => return,
    };
}
