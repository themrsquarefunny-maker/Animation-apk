# Animation timeline: layers × frames

## Intent
Replace "one top-level layer or group = one frame" with a grid. Every layer exists on every
frame, and each layer changes its drawing only where the animator says so, without copies.

```
A: X----X--X---X      X = new drawing
B: X--X------X-X      - = previous drawing held
C: --X--X---X--X      leading - = nothing yet
```

## Goals
- X layers give X timeline rows on every frame.
- A drawing is held until the layer's next drawing; holds cost no memory.
- Krita-like grid in a floating, collapsible panel (proposal 2).
- Android tablet only.

## Non-goals
- Converting animations made with the old system.
- Changing Page Assist.
- Desktop or iPad timeline UI (they must still compile).
- Tweening, audio, camera, per-drawing opacity.

## Constraints
- Document layers, GPU textures, undo and saving are all per layer.
- Each drawing counts toward the canvas's layer limit.

## Approaches
| | What | Trade-off |
|---|---|---|
| **A (chosen)** | A drawing is an ordinary paint layer inside a group-like "track" | Reuses painting, undo, saving, compression; group features need checking |
| B | A layer holds several images itself | Cleaner model; rewrites renderer, undo, save and export |
| Rejected | Keep group = frame, change only the UI | Still needs copies for unchanged layers |

## Model
- **Track:** a `LayerKind::Group` marked `track`. It carries the row's name, visibility,
  opacity, blend mode, lock and onion switch.
- **Drawing:** a paint layer in a track with a start frame. Starts are unique per track.
- **Blank drawing:** a drawing with no pixels.
- **Plain layer:** shown on every frame; appears as a row with one drawing at frame 1.
  It becomes a track (same name and settings) when it gets a second drawing, or its
  first drawing is moved off frame 1.
- **Folder:** an ordinary group. Shown as a collapsible row with its layers indented.
- **Animation settings** gain `frame` (playhead) and `length` (frame count). `length`
  grows when a drawing goes past it and can be set by hand. `holds`, `background` and
  `foreground` are ignored by Animation Assist; Page Assist keeps using them.
- The drawing shown at frame `f` is the one with the greatest start ≤ `f`.
- New fields default to "off", so old artworks open as plain layers and folders.

## Behaviour
- Animation Assist stays the switch for the timeline. Off, tracks still show the drawing at
  the playhead.
- A new layer made while a drawing is current goes above its track, never inside it.
  Layers can't be dragged into or out of a track.
- Moving the playhead shows each track's drawing for that frame. It is not an undo step.
- The current layer follows the playhead: painting goes to the shown drawing.
- Painting on a held frame edits the held drawing. With **auto-key** on (a setting, off by
  default), it first makes a new drawing there, copied from the held one.
- Painting before a track's first drawing makes a drawing at that frame.
- Actions on the selected cell: new blank drawing, new copy of the held drawing, delete
  drawing, insert frame, remove frame (these two shift every layer). Drag moves a
  drawing along its row. All are undoable.
- Deleting a track's last drawing leaves one blank drawing.
- **Onion skin:** the previous and next N *drawings* of each row with onion on, tinted with
  the existing before/after colours and opacity.
- Playback keeps fps and loop / ping-pong / one shot.

## Timeline UI
- Floating panel at the bottom, replacing Animation Assist's bar.
- Header: first, previous, play, next, frame number; + Drawing, + Blank, Delete, Onion,
  Settings, expand/collapse.
- Collapsed: frame numbers and the current layer's row. Expanded: all rows, scrolling both
  ways, with the name column fixed.
- Row: visibility, name, lock, alpha lock, onion.
- Cells: filled = drawing, line = held, hollow = blank, empty = nothing yet.
- Long press on a cell opens its actions. Tap selects layer and frame; dragging the frame
  numbers scrubs.
- The panel hides while a stroke goes under it.
- Landscape and portrait.

## Rest of the app
- **Layers panel:** a track is one row, not expandable, thumbnail of the shown drawing.
  Name, visibility, opacity, blend and lock act on the track; clear, fill, transform and
  adjustments act on the shown drawing. Reordering layers happens here. Duplicate and
  delete take the whole track.
- **Export:** GIF, APNG and video render frames 0 to `length − 1`. Still pictures and the
  gallery thumbnail use the current frame.
- **Files:** autosave stores the new fields with the document. `.procraft` / `.procreate`
  export writes them as extra keys; other apps see groups of layers. PSD gets the same
  groups.
- **In-between plugin:** works between a drawing and the next one in its row, when there is
  a free frame between them.

## First-version limits
- Layers with a mask, clipping layers, text layers and filter layers can't get a second
  drawing; the app says why. They still show on every frame.
- Tracks can't be merged down or flattened.

## Verification
- Engine unit tests: drawing shown per frame, plain layer to track, insert/remove frame,
  save round trip.
- Build and install on the tablet; the owner checks the UI there.
- Measure playback with many drawings on the tablet, since drawings not in use are
  compressed off the GPU.

## Suggested order
1. Model and tests. 2. Rendering a frame and painting on it. 3. Timeline UI.
4. Playback and onion skin. 5. Export, files, Layers panel.

## Left to the builder
Field names, sizes and colours (follow the app's theme), how the UI reads the grid from
the core, and how much of the old frame code stays for Page Assist.
