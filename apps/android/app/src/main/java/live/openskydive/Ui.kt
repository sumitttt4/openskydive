package live.openskydive

import android.animation.ValueAnimator
import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.RuntimeShader
import android.graphics.Shader
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.RippleDrawable
import android.content.res.ColorStateList
import android.os.Build
import android.os.SystemClock
import android.view.Gravity
import android.view.View
import android.widget.TextView
import android.annotation.TargetApi
import kotlin.math.roundToInt
import kotlin.math.sin

/** What the orb shows. Colours and pace match the orb on Windows. */
enum class Phase(val color: Int, val speed: Float, val finished: Boolean = false) {
    IDLE(0xff2a7bff.toInt(), 0.8f), LISTENING(0xff1a73f2.toInt(), 2.4f), THINKING(0xff6b5cff.toInt(), 3f),
    ACTING(0xff1a73f2.toInt(), 2.4f), ASKING(0xffe39a10.toInt(), 1.2f), DONE(0xff13a36a.toInt(), 0.8f, true),
    FAILED(0xffd23b3b.toInt(), 0.6f, true), STOPPED(0xff8a929b.toInt(), 0.4f, true),
}

/** Colours, type and the few shapes every screen shares. */
class Ui(private val context: Context) {
    companion object {
        const val INK = 0xfffafafa.toInt()
        const val MUTED = 0xffadadad.toInt()
        const val RAISED = 0xff1c1c1c.toInt()
        const val LINE = 0xff353535.toInt()
        const val GOOD = 0xff36c98f.toInt()
        const val BLUE = 0xff6ea6ff.toInt()
    }

    private val manrope by lazy { context.resources.getFont(R.font.manrope) }

    fun dp(v: Int) = (v * context.resources.displayMetrics.density).roundToInt()

    fun <T : TextView> style(view: T, size: Float, color: Int, weight: Int): T = view.apply {
        textSize = size; setTextColor(color); typeface = manrope
        // Changing the input type resets the weight without clearing this, so set it afresh.
        fontVariationSettings = null; fontVariationSettings = "'wght' $weight"
    }

    fun text(value: String, size: Float, color: Int = INK, weight: Int = 500) =
        style(TextView(context), size, color, weight).apply { text = value }

    fun shape(color: Int, radius: Int, line: Int? = null) = GradientDrawable().apply {
        setColor(color); cornerRadius = dp(radius).toFloat(); line?.let { setStroke(dp(1), it) }
    }

    fun tappable(color: Int, radius: Int, line: Int? = null) =
        RippleDrawable(ColorStateList.valueOf(0x33888888), shape(color, radius, line), shape(Color.WHITE, radius))

    fun pillButton(label: String, color: Int, ink: Int, click: () -> Unit) = text(label, 14f, ink, 700).apply {
        background = tappable(color, 22); gravity = Gravity.CENTER; minWidth = dp(64)
        setPadding(dp(18), 0, dp(18), 0); isClickable = true; isFocusable = true
        accessibilityDelegate = asButton
        setOnClickListener { click() }
    }

    val asButton = object : View.AccessibilityDelegate() {
        override fun onInitializeAccessibilityNodeInfo(host: View, info: android.view.accessibility.AccessibilityNodeInfo) {
            super.onInitializeAccessibilityNodeInfo(host, info)
            info.className = "android.widget.Button"
        }
    }
}

/** The fluid orb from the Windows app. It stays still when the phone has animations turned off. */
class OrbView(context: Context) : View(context) {
    var phase = Phase.IDLE
        set(value) { if (field != value) { field = value; invalidate() } }
    /** How loud the microphone hears you, 0 to 1. */
    var level = 0f
        set(value) { field = value.coerceIn(0f, 1f) }

    private val paint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val fluid = if (Build.VERSION.SDK_INT >= 33) runCatching { Fluid() }.getOrNull() else null
    private var clock = 4f
    private var last = 0L
    private var size = 1f

    override fun onDraw(canvas: Canvas) {
        val now = SystemClock.uptimeMillis()
        val moving = ValueAnimator.areAnimatorsEnabled()
        if (moving && last != 0L) clock += (now - last).coerceAtMost(100) / 1000f * phase.speed
        last = now
        // The orb swells a little while you speak.
        size += ((if (phase == Phase.LISTENING) 0.9f + 0.1f * level else 0.94f) - size) * 0.2f
        val d = minOf(width, height).toFloat()
        val r = d / 2 * size
        if (Build.VERSION.SDK_INT >= 33 && fluid != null) paint.shader = fluid.at(d, clock, phase.color)
        else {
            val sway = sin(clock * 0.6f) * d * 0.18f
            paint.shader = LinearGradient(d / 2 + sway, d * 0.08f, d / 2 - sway, d * 0.95f,
                intArrayOf(Color.WHITE, 0xffd5e4ff.toInt(), phase.color), floatArrayOf(0f, 0.35f, 0.85f), Shader.TileMode.CLAMP)
        }
        canvas.save()
        canvas.translate((width - d) / 2, (height - d) / 2)
        canvas.drawCircle(d / 2, d / 2, r, paint)
        canvas.restore()
        if (moving) postInvalidateOnAnimation()
    }

    @TargetApi(33)
    private class Fluid {
        private val shader = RuntimeShader("""
            uniform float size; uniform float time; layout(color) uniform half4 tint;
            float hash(float2 p){return fract(sin(dot(p,float2(127.1,311.7)))*43758.5453123);}
            float noise(float2 p){float2 i=floor(p);float2 f=fract(p);float2 u=f*f*(3.0-2.0*f);
              return mix(mix(hash(i),hash(i+float2(1,0)),u.x),mix(hash(i+float2(0,1)),hash(i+float2(1,1)),u.x),u.y);}
            float fbm(float2 p){float v=0.0;float a=0.6;for(int i=0;i<3;i++){v+=a*noise(p);p*=2.0;a*=0.5;}return v;}
            half4 main(float2 xy){
              float2 uv=float2(xy.x/size,1.0-xy.y/size);
              float t=time*0.22;
              float2 drift=float2(sin(t)+0.6*sin(t*1.7+1.3),cos(t*0.8)+0.6*cos(t*1.3+2.1));
              float2 p=float2(uv.x*1.8,uv.y)+drift*0.7;
              float2 q=float2(fbm(p+drift),fbm(p+float2(3.2,1.5)-drift));
              float f=fbm(p+1.2*q);
              float shade=clamp(clamp(1.0-uv.y,0.0,1.0)+(f-0.5)*0.8*smoothstep(0.0,0.3,uv.y),0.0,1.0);
              half3 white=half3(0.99,1.0,1.0);
              half3 col=mix(white,mix(white,tint.rgb,0.5),half(smoothstep(0.28,0.52,shade)));
              col=mix(col,tint.rgb,half(smoothstep(0.58,0.88,shade)));
              return half4(col,1.0);
            }""".trimIndent())

        fun at(size: Float, time: Float, color: Int): Shader = shader.apply {
            setFloatUniform("size", size); setFloatUniform("time", time); setColorUniform("tint", color)
        }
    }
}
