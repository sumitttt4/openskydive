package live.openskydive

import android.accessibilityservice.AccessibilityService
import android.accessibilityservice.GestureDescription
import android.graphics.Bitmap
import android.graphics.Color
import android.graphics.Path
import android.graphics.PixelFormat
import android.graphics.Rect
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.text.InputType
import android.util.Base64
import android.view.Display
import android.view.Gravity
import android.view.View
import android.view.WindowManager
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityNodeInfo
import android.widget.LinearLayout
import android.widget.TextView
import kotlinx.coroutines.suspendCancellableCoroutine
import java.io.ByteArrayOutputStream
import kotlin.coroutines.resume
import kotlin.math.roundToInt

/**
 * Phone control through Android's accessibility service: taps, swipes, typing,
 * reading on-screen controls and screenshots. The approach to gestures and text
 * entry follows Joyride (MIT, Thomas Dimson and contributors); see NOTICE.
 */
class ControlService : AccessibilityService() {
    companion object {
        @Volatile var instance: ControlService? = null
            private set
    }

    private val main = Handler(Looper.getMainLooper())
    private val HIDE = Any()
    private var pill: View? = null
    private var pillText: TextView? = null
    private var allowRow: LinearLayout? = null
    private var orb: OrbView? = null
    private var stopButton: View? = null
    private var onAllow: ((Boolean) -> Unit)? = null

    override fun onServiceConnected() {
        instance = this
    }

    override fun onDestroy() {
        hidePill()
        if (instance === this) instance = null
        super.onDestroy()
    }

    override fun onAccessibilityEvent(event: AccessibilityEvent?) {}
    override fun onInterrupt() {}

    val screen: Rect get() = getSystemService(WindowManager::class.java).currentWindowMetrics.bounds

    fun toPx(x: Int, y: Int): Pair<Float, Float> {
        val s = screen
        return Pair(s.width() * x / 1000f, s.height() * y / 1000f)
    }

    // ---- Gestures -------------------------------------------------------

    private suspend fun gesture(stroke: GestureDescription.StrokeDescription): Boolean =
        suspendCancellableCoroutine { cont ->
            val g = GestureDescription.Builder().addStroke(stroke).build()
            val ok = try {
                dispatchGesture(g, object : GestureResultCallback() {
                    override fun onCompleted(d: GestureDescription) { if (cont.isActive) cont.resume(true) }
                    override fun onCancelled(d: GestureDescription) { if (cont.isActive) cont.resume(false) }
                }, main)
            } catch (e: RuntimeException) { false }
            if (!ok && cont.isActive) cont.resume(false)
        }

    suspend fun tap(x: Int, y: Int, holdMs: Long = 50): Boolean {
        val (px, py) = toPx(x, y)
        return gesture(GestureDescription.StrokeDescription(Path().apply { moveTo(px, py) }, 0, holdMs))
    }

    suspend fun swipe(x1: Int, y1: Int, x2: Int, y2: Int, ms: Long = 300): Boolean {
        val (ax, ay) = toPx(x1, y1); val (bx, by) = toPx(x2, y2)
        return gesture(GestureDescription.StrokeDescription(Path().apply { moveTo(ax, ay); lineTo(bx, by) }, 0, ms))
    }

    suspend fun scroll(down: Boolean): Boolean =
        if (down) swipe(500, 720, 500, 300) else swipe(500, 300, 500, 720)

    fun back() = performGlobalAction(GLOBAL_ACTION_BACK)
    fun home() = performGlobalAction(GLOBAL_ACTION_HOME)
    fun recents() = performGlobalAction(GLOBAL_ACTION_RECENTS)

    // ---- Text -----------------------------------------------------------

    private fun sensitive(type: Int) = when (type and (InputType.TYPE_MASK_CLASS or InputType.TYPE_MASK_VARIATION)) {
        0x81, 0x91, 0xe1, 0x12 -> true
        else -> false
    }

    private fun focusedField(): AccessibilityNodeInfo? =
        findFocus(AccessibilityNodeInfo.FOCUS_INPUT)?.takeIf { it.isEditable }

    /** Types into the focused field. Never types into password fields. */
    fun type(text: String): String? {
        val node = focusedField() ?: return "No text field is focused. Tap the field first."
        if (node.isPassword || sensitive(node.inputType)) return "That is a password field. Type it yourself."
        val existing = if (node.isShowingHintText) "" else node.text?.toString().orEmpty()
        val start = node.textSelectionStart.takeIf { it in 0..existing.length } ?: existing.length
        val end = node.textSelectionEnd.takeIf { it in start..existing.length } ?: start
        val result = existing.replaceRange(start, end, text)
        val ok = node.performAction(AccessibilityNodeInfo.ACTION_SET_TEXT, Bundle().apply {
            putCharSequence(AccessibilityNodeInfo.ACTION_ARGUMENT_SET_TEXT_CHARSEQUENCE, result)
        })
        return if (ok) null else "This field didn't accept text."
    }

    fun enter(): Boolean {
        val node = focusedField() ?: return false
        return node.performAction(AccessibilityNodeInfo.AccessibilityAction.ACTION_IME_ENTER.id)
    }

    // ---- Reading the screen --------------------------------------------

    fun foregroundApp(): String = rootInActiveWindow?.packageName?.toString().orEmpty()

    /** Text of the browser's address bar, or "" outside a browser. */
    fun pageAddress(): String {
        val root = rootInActiveWindow ?: return ""
        if (!Privacy.isBrowser(root.packageName?.toString().orEmpty())) return ""
        val stack = ArrayDeque<AccessibilityNodeInfo>().apply { add(root) }
        var seen = 0
        while (stack.isNotEmpty() && seen++ < 400) {
            val n = stack.removeLast()
            val id = n.viewIdResourceName.orEmpty()
            if (id.endsWith("url_bar") || id.endsWith("url_field") || id.endsWith("location_bar_edit_text")
                || id.endsWith("mozac_browser_toolbar_url_view") || id.endsWith("search_box_text")) {
                return n.text?.toString().orEmpty()
            }
            for (i in 0 until n.childCount) n.getChild(i)?.let(stack::add)
        }
        return ""
    }

    /** Visible controls with text, centre on the 0-1000 grid. Password text is never read. */
    fun nodes(limit: Int = 80): List<Pair<UiNode, Rect>> {
        val root = rootInActiveWindow ?: return emptyList()
        val s = screen
        val out = ArrayList<Pair<UiNode, Rect>>()
        val stack = ArrayDeque<AccessibilityNodeInfo>().apply { add(root) }
        while (stack.isNotEmpty() && out.size < limit) {
            val n = stack.removeLast()
            for (i in n.childCount - 1 downTo 0) n.getChild(i)?.let(stack::add)
            if (!n.isVisibleToUser) continue
            val label = when {
                n.isPassword -> "password field"
                else -> listOfNotNull(n.text, n.contentDescription, n.hintText)
                    .map { it.toString().trim() }.firstOrNull { it.isNotEmpty() }
            } ?: continue
            if (!(n.isClickable || n.isEditable || n.isCheckable || n.isLongClickable || label.length > 1)) continue
            val r = Rect(); n.getBoundsInScreen(r)
            if (r.isEmpty || !Rect.intersects(r, s)) continue
            val role = n.className?.toString()?.substringAfterLast('.')?.removeSuffix("View")?.ifBlank { "Item" } ?: "Item"
            out += UiNode(
                label = Privacy.redact(label.replace('\n', ' ')),
                role = if (n.isEditable) "Field" else role,
                x = ((r.exactCenterX() - s.left) * 1000 / s.width()).roundToInt().coerceIn(0, 1000),
                y = ((r.exactCenterY() - s.top) * 1000 / s.height()).roundToInt().coerceIn(0, 1000),
                clickable = n.isClickable,
                editable = n.isEditable,
                focused = n.isFocused,
            ) to r
        }
        return out
    }

    /** Label of the smallest control under a grid point, used for the approval check. */
    fun labelAt(x: Int, y: Int, nodes: List<Pair<UiNode, Rect>>): String {
        val (px, py) = toPx(x, y)
        return nodes.filter { it.second.contains(px.toInt(), py.toInt()) }
            .minByOrNull { it.second.width() * it.second.height() }?.first?.label.orEmpty()
    }

    /** Screenshot as base64 JPEG, about 720 px wide, or null when Android refuses.
     *  [masks] (screen pixels) are blacked out first: password boxes and visible secrets. */
    suspend fun screenshot(masks: List<Rect> = emptyList()): String? = suspendCancellableCoroutine { cont ->
        try {
            takeScreenshot(Display.DEFAULT_DISPLAY, mainExecutor, object : TakeScreenshotCallback {
                override fun onSuccess(result: ScreenshotResult) {
                    val jpeg = try {
                        val hw = Bitmap.wrapHardwareBuffer(result.hardwareBuffer, result.colorSpace)
                        val soft = hw?.copy(Bitmap.Config.ARGB_8888, masks.isNotEmpty())
                        result.hardwareBuffer.close()
                        if (soft != null && masks.isNotEmpty()) {
                            val canvas = android.graphics.Canvas(soft)
                            val black = android.graphics.Paint().apply { color = android.graphics.Color.BLACK }
                            for (m in masks) canvas.drawRect(Rect(m).apply { inset(-dp(4), -dp(4)) }, black)
                        }
                        soft?.let {
                            val w = 720; val h = (it.height * w / it.width.toFloat()).roundToInt()
                            val scaled = Bitmap.createScaledBitmap(it, w, h, true)
                            val out = ByteArrayOutputStream()
                            scaled.compress(Bitmap.CompressFormat.JPEG, 70, out)
                            Base64.encodeToString(out.toByteArray(), Base64.NO_WRAP)
                        }
                    } catch (e: RuntimeException) { null }
                    if (cont.isActive) cont.resume(jpeg)
                }
                override fun onFailure(errorCode: Int) { if (cont.isActive) cont.resume(null) }
            })
        } catch (e: RuntimeException) { if (cont.isActive) cont.resume(null) }
    }

    // ---- Floating pill --------------------------------------------------

    private fun dp(v: Int) = (v * resources.displayMetrics.density).roundToInt()

    fun showPill(message: String, phase: Phase = Phase.ACTING) = main.post {
        main.removeCallbacksAndMessages(HIDE)
        if (pill == null && !buildPill()) return@post
        pillText?.text = message
        orb?.phase = phase
        stopButton?.visibility = if (phase.finished) View.GONE else View.VISIBLE
    }

    private fun buildPill(): Boolean {
        val ui = Ui(this)
        val ball = OrbView(this)
        val msg = ui.text("", 14f, Ui.INK, 600).apply {
            maxLines = 3; accessibilityLiveRegion = View.ACCESSIBILITY_LIVE_REGION_POLITE
        }
        val stop = ui.pillButton("Stop", Ui.RAISED, Ui.INK) { Agent.stop() }
        val allow = LinearLayout(this).apply {
            visibility = View.GONE
            addView(ui.pillButton("Skip", Ui.RAISED, Ui.INK) { answer(false) }, LinearLayout.LayoutParams(0, ui.dp(44), 1f))
            addView(ui.pillButton("Allow", Ui.INK, Color.BLACK) { answer(true) }, LinearLayout.LayoutParams(0, ui.dp(44), 1f).apply { marginStart = ui.dp(8) })
        }
        val box = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(ui.dp(10), ui.dp(8), ui.dp(8), ui.dp(8))
            background = ui.shape(Color.BLACK, 30, Ui.LINE)
            addView(LinearLayout(context).apply {
                gravity = Gravity.CENTER_VERTICAL
                addView(ball, LinearLayout.LayoutParams(ui.dp(32), ui.dp(32)))
                addView(msg, LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f).apply { marginStart = ui.dp(12); marginEnd = ui.dp(10) })
                addView(stop, LinearLayout.LayoutParams(LinearLayout.LayoutParams.WRAP_CONTENT, ui.dp(44)))
            })
            addView(allow, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT).apply { topMargin = ui.dp(8) })
        }
        val wm = getSystemService(WindowManager::class.java)
        val top = wm.currentWindowMetrics.windowInsets.getInsets(android.view.WindowInsets.Type.systemBars() or android.view.WindowInsets.Type.displayCutout()).top
        val lp = WindowManager.LayoutParams(
            minOf(screen.width() - ui.dp(24), ui.dp(420)), WindowManager.LayoutParams.WRAP_CONTENT,
            WindowManager.LayoutParams.TYPE_ACCESSIBILITY_OVERLAY,
            WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN,
            PixelFormat.TRANSLUCENT,
        ).apply { gravity = Gravity.TOP or Gravity.CENTER_HORIZONTAL; y = top + ui.dp(6); fitInsetsTypes = 0 }
        try { wm.addView(box, lp) } catch (e: RuntimeException) { return false }
        pill = box; pillText = msg; allowRow = allow; orb = ball; stopButton = stop
        return true
    }

    fun hidePillLater(ms: Long = 2500) {
        main.removeCallbacksAndMessages(HIDE)
        main.postAtTime({ if (!Agent.running) hidePill() }, HIDE, android.os.SystemClock.uptimeMillis() + ms)
    }

    fun hidePill() = main.post {
        answer(false)
        pill?.let { try { getSystemService(WindowManager::class.java).removeView(it) } catch (_: RuntimeException) {} }
        pill = null; pillText = null; allowRow = null; orb = null; stopButton = null
    }

    /** Shows Allow / Skip on the pill and waits for the answer. */
    suspend fun ask(question: String): Boolean = suspendCancellableCoroutine { cont ->
        main.post {
            showPill(question, Phase.ASKING)
            main.post {
                allowRow?.visibility = View.VISIBLE
                onAllow = { ok -> if (cont.isActive) cont.resume(ok) }
            }
        }
        cont.invokeOnCancellation { main.post { answer(false) } }
    }

    private fun answer(ok: Boolean) {
        allowRow?.visibility = View.GONE
        val cb = onAllow; onAllow = null
        cb?.invoke(ok)
    }
}
