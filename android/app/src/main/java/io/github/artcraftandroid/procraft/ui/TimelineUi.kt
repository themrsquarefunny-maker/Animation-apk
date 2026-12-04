package io.github.artcraftandroid.procraft.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.awaitHorizontalTouchSlopOrCancellation
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.horizontalDrag
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.artcraftandroid.procraft.canvas.CanvasViewModel
import io.github.artcraftandroid.procraft.core.TimelineRow
import io.github.artcraftandroid.procraft.core.TimelineState
import kotlin.math.roundToInt

private val CellWidth = 34.dp
private val RowHeight = 38.dp
private val RulerHeight = 26.dp
private val NameWidth = 210.dp
private val DrawingFill = Color(0xFF5B8FC4)
private val Playhead = Color(0xFFF0A030)
private val PanelFill get() = if (Pc.light) Color(0xFFE4E4E4) else Color(0xFF2E2E2E)
private val HeaderFill get() = if (Pc.light) Color(0xFFD0D0D0) else Color(0xFF383838)
private val LineColor get() = if (Pc.light) Color(0xFFBDBDBD) else Color(0xFF252525)
private val Ink get() = if (Pc.light) Color(0xFF393939) else Color(0xFFD0D0D0)

/** Frames past the end the grid offers. */
private const val SPARE_FRAMES = 24

/** The timeline: a row a layer, a column a frame, floating at the bottom. */
@Composable
fun BoxScope.TimelineBar(vm: CanvasViewModel) {
    val t = vm.timeline ?: return
    val narrow = windowWidth() < 880.dp
    Column(
        Modifier.align(Alignment.BottomCenter).padding(16.dp).widthIn(max = 880.dp).fillMaxWidth(),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        if (vm.animationSettingsOpen) TimelineSettings(vm, t)
        else vm.timelineMenu?.let { (row, frame) -> CellMenu(vm, row, frame) }
        Column(
            Modifier.fillMaxWidth()
                .onGloballyPositioned { vm.timelineBounds = it.boundsInWindow() }
                .alpha(if (vm.timelineAway) 0f else 1f)
                .clip(RoundedCornerShape(20.dp)).background(PanelFill)
                // its touches never reach the canvas
                .pointerInput(Unit) { detectTapGestures { } },
        ) {
            Header(vm, t, narrow)
            Grid(vm, t)
        }
    }
}

@Composable
private fun Header(vm: CanvasViewModel, t: TimelineState, narrow: Boolean) {
    val row = t.rows.firstOrNull { it.current && !it.folder }
    val frame = t.frame.toInt()
    Row(
        Modifier.fillMaxWidth().height(46.dp).background(HeaderFill).horizontalScroll(rememberScrollState()).padding(horizontal = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Key("⏮︎") { vm.seekTimeline(0) }
        Key("◀︎") { vm.seekTimeline(frame - 1) }
        Key(if (vm.playingFrame != null) "■︎" else "▶︎") { vm.togglePlaying() }
        Key("▷︎") { vm.seekTimeline(frame + 1) }
        Key("⏭︎") { vm.seekTimeline(t.length.toInt() - 1) }
        Text("# ${(vm.playingFrame ?: frame) + 1}", color = Ink, fontSize = 15.sp, modifier = Modifier.padding(horizontal = 10.dp).widthIn(min = 40.dp))
        Spacer(Modifier.width(if (narrow) 4.dp else 40.dp))
        Key(if (narrow) "+" else "+ Drawing") { row?.let { vm.newDrawing(it.id, frame, copy = true) } }
        Key(if (narrow) "□" else "+ Blank") { row?.let { vm.newDrawing(it.id, frame, copy = false) } }
        Key(if (narrow) "✕" else "Delete") { row?.let { vm.deleteDrawing(it.id, frame) } }
        Key("Onion", lit = row?.onion == true) { row?.let { vm.setRowOnion(it.id, !it.onion) } }
        Key(if (narrow) "⚙︎" else "Settings", lit = vm.animationSettingsOpen) {
            vm.timelineMenu = null
            vm.animationSettingsOpen = !vm.animationSettingsOpen
        }
        Key(if (vm.timelineExpanded) "▾" else "▴") { vm.timelineExpanded = !vm.timelineExpanded }
    }
}

@Composable
private fun Key(label: String, lit: Boolean = false, onClick: () -> Unit) {
    Box(
        Modifier.padding(end = 6.dp).height(34.dp).widthIn(min = 34.dp).clip(RoundedCornerShape(7.dp))
            .background(if (lit) Pc.Accent else Color(0x22808080)).clickable(onClick = onClick).padding(horizontal = 9.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(label, color = if (lit) Color.White else Ink, fontSize = 15.sp, maxLines = 1)
    }
}

@Composable
private fun Grid(vm: CanvasViewModel, t: TimelineState) {
    val rows = if (vm.timelineExpanded) t.rows else t.rows.filter { it.current }.ifEmpty { t.rows.take(1) }
    val frames = maxOf(t.length.toInt(), t.frame.toInt() + 1) + SPARE_FRAMES
    val across = rememberScrollState()
    val down = rememberScrollState()
    val shown = vm.playingFrame ?: t.frame.toInt()
    Row {
        Box(Modifier.size(NameWidth, RulerHeight).background(HeaderFill).padding(start = 12.dp), contentAlignment = Alignment.CenterStart) {
            Text("Layers", color = Ink, fontSize = 13.sp)
        }
        Box(Modifier.weight(1f).horizontalScroll(across)) { Ruler(vm, t, frames, shown) }
    }
    Row(Modifier.heightIn(max = RowHeight * 5).verticalScroll(down)) {
        Column(Modifier.width(NameWidth)) { for (row in rows) RowName(vm, row, t.frame.toInt()) }
        Column(Modifier.weight(1f).horizontalScroll(across)) { for (row in rows) Cells(vm, row, t, frames, shown) }
    }
}

@Composable
private fun Ruler(vm: CanvasViewModel, t: TimelineState, frames: Int, shown: Int) {
    val seek by rememberUpdatedState(vm::seekTimeline)
    Row(
        Modifier.height(RulerHeight)
            .pointerInput(Unit) { detectTapGestures { seek((it.x / CellWidth.toPx()).toInt()) } }
            .pointerInput(Unit) {
                detectHorizontalDragGestures { change, _ ->
                    change.consume()
                    seek((change.position.x / CellWidth.toPx()).toInt())
                }
            },
    ) {
        for (f in 0 until frames) {
            Box(Modifier.size(CellWidth, RulerHeight).background(if (f == shown) Playhead else HeaderFill), contentAlignment = Alignment.Center) {
                Text(
                    "${f + 1}", fontSize = 12.sp,
                    color = if (f == shown) Color.Black else Ink.copy(alpha = if (f < t.length.toInt()) 1f else 0.4f),
                )
            }
        }
    }
}

@Composable
private fun RowName(vm: CanvasViewModel, row: TimelineRow, frame: Int) {
    Row(
        Modifier.size(NameWidth, RowHeight).background(if (row.current) Pc.Accent.copy(alpha = 0.35f) else PanelFill)
            .clickable { vm.selectTimeline(row.id, frame) }.padding(start = 8.dp + 12.dp * row.depth.toInt()),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Toggle(if (row.visible) "◉" else "○", row.visible) { vm.setRowVisible(row.id, !row.visible) }
        Text(
            if (row.folder) "▸ ${row.name}" else row.name,
            color = Ink, fontSize = 14.sp, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f),
        )
        Toggle("🔒︎", row.locked) { vm.setRowLocked(row.id, !row.locked) }
        if (!row.folder) {
            Toggle("α", row.alphaLock) { vm.setRowAlphaLock(row.id, !row.alphaLock) }
            Toggle("☼︎", row.onion) { vm.setRowOnion(row.id, !row.onion) }
        }
    }
}

@Composable
private fun Toggle(glyph: String, on: Boolean, onClick: () -> Unit) {
    Box(Modifier.size(28.dp, RowHeight).clickable(onClick = onClick), contentAlignment = Alignment.Center) {
        Text(glyph, color = if (on) Ink else Ink.copy(alpha = 0.35f), fontSize = 15.sp)
    }
}

@Composable
private fun Cells(vm: CanvasViewModel, row: TimelineRow, t: TimelineState, frames: Int, shown: Int) {
    val current by rememberUpdatedState(row)
    // a dragged drawing: where from and where it is now
    var dragged by remember { mutableStateOf<Pair<Int, Int>?>(null) }
    Box(
        Modifier.size(CellWidth * frames, RowHeight)
            .pointerInput(row.id) {
                detectTapGestures(
                    onTap = { vm.selectTimeline(current.id, (it.x / CellWidth.toPx()).toInt()) },
                    onLongPress = { vm.openCellMenu(current.id, (it.x / CellWidth.toPx()).toInt()) },
                )
            }
            // a drawing drags along its row; elsewhere a drag scrolls
            .pointerInput(row.id) {
                awaitEachGesture {
                    val down = awaitFirstDown(requireUnconsumed = false)
                    fun cell(x: Float) = (x / CellWidth.toPx()).toInt().coerceAtLeast(0)
                    val from = cell(down.position.x)
                    if (current.drawings.none { it.start.toInt() == from }) return@awaitEachGesture
                    val start = awaitHorizontalTouchSlopOrCancellation(down.id) { change, _ -> change.consume() }
                        ?: return@awaitEachGesture
                    vm.timelineMenu = null
                    dragged = from to cell(start.position.x)
                    val dropped = horizontalDrag(start.id) {
                        it.consume()
                        dragged = from to cell(it.position.x)
                    }
                    val to = dragged?.second
                    dragged = null
                    if (dropped && to != null && to != from) vm.moveDrawing(current.id, from, to)
                }
            }
            .drawBehind {
                val w = CellWidth.toPx()
                val starts = current.drawings.associateBy { it.start.toInt() }
                var held = false
                for (f in 0 until frames) {
                    val x = f * w
                    if (f == shown) drawRect(Playhead.copy(alpha = if (current.current) 0.35f else 0.15f), Offset(x, 0f), Size(w, size.height))
                    drawRect(LineColor, Offset(x + w - 1f, 0f), Size(1f, size.height))
                    if (current.folder) continue
                    val drawing = starts[f]
                    if (drawing != null) {
                        drawing(x, w, drawing.blank)
                        held = !drawing.blank
                    } else if (held && f < t.length.toInt()) {
                        drawRect(DrawingFill, Offset(x, size.height / 2 - 1.dp.toPx()), Size(w, 2.dp.toPx()))
                    }
                }
                dragged?.let { (from, to) ->
                    drawRect(Playhead, Offset(to * w, 0f), Size(w, size.height), style = Stroke(2.dp.toPx()))
                    drawing(to * w, w, starts[from]?.blank == true)
                }
                drawRect(LineColor, Offset(0f, size.height - 1f), Size(size.width, 1f))
            },
    )
}

private fun DrawScope.drawing(x: Float, w: Float, blank: Boolean) {
    val inset = Offset(5.dp.toPx(), 7.dp.toPx())
    drawRoundRect(
        DrawingFill, Offset(x, 0f) + inset, Size(w - 2 * inset.x, size.height - 2 * inset.y), CornerRadius(3.dp.toPx()),
        style = if (blank) Stroke(2.dp.toPx()) else androidx.compose.ui.graphics.drawscope.Fill,
    )
}

@Composable
private fun CellMenu(vm: CanvasViewModel, row: ULong, frame: Int) {
    val items = buildList<Pair<String, () -> Unit>> {
        add("New blank drawing" to { vm.newDrawing(row, frame, copy = false) })
        add("Duplicate held drawing" to { vm.newDrawing(row, frame, copy = true) })
        add("Delete drawing" to { vm.deleteDrawing(row, frame) })
        add("Insert frame" to { vm.insertFrame(frame) })
        add("Remove frame" to { vm.removeFrame(frame) })
        if (vm.tweensOn) add("In-between" to { vm.addInbetween(row, frame) })
    }
    AnimationPopover(260.dp, 130.dp, Modifier) {
        AnimationGroup {
            items.forEachIndexed { i, (label, act) ->
                if (i > 0) AnimationRowLine()
                MenuRow(label) {
                    vm.timelineMenu = null
                    act()
                }
            }
            AnimationRowLine()
            MenuRow("Cancel") { vm.timelineMenu = null }
        }
    }
}

@Composable
private fun MenuRow(label: String, onClick: () -> Unit) {
    Box(Modifier.fillMaxWidth().height(44.dp).clickable(onClick = onClick).padding(start = 16.dp), contentAlignment = Alignment.CenterStart) {
        Text(label, color = Pc.PanelTitle, fontSize = 17.sp)
    }
}

@Composable
private fun TimelineSettings(vm: CanvasViewModel, t: TimelineState) {
    var colors by remember { mutableStateOf(false) }
    AnimationPopover(AnimationSettingsWidth, AnimationSettingsWidth / 2, Modifier) {
        Column(Modifier.heightIn(max = 420.dp).verticalScroll(rememberScrollState())) {
            if (colors) {
                OnionColorsPage(vm) { colors = false }
            } else {
                AnimationGroup {
                    AnimationToggleRow("Auto-key", t.autoKey, 44.dp) { vm.setAutoKey(!t.autoKey) }
                    AnimationRowLine()
                    Row(Modifier.fillMaxWidth().height(44.dp).padding(start = 16.dp, end = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                        Text("Length: ${t.length}", color = Pc.PanelTitle, fontSize = 17.sp, modifier = Modifier.weight(1f))
                        Key("−") { vm.setTimelineLength(t.length.toInt() - 1) }
                        Key("+") { vm.setTimelineLength(t.length.toInt() + 1) }
                    }
                }
                AnimationSettingsPage(vm) { colors = true }
            }
        }
    }
}
