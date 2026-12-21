package live.openskydive

import android.Manifest
import android.app.Activity
import android.content.ComponentName
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.net.Uri
import android.os.Bundle
import android.provider.Settings
import android.speech.RecognitionListener
import android.speech.RecognizerIntent
import android.speech.SpeechRecognizer
import android.text.InputType
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.view.inputmethod.EditorInfo
import android.widget.AdapterView
import android.widget.ArrayAdapter
import android.widget.Button
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.Spinner
import android.widget.TextView
import kotlin.math.roundToInt
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** One screen: connect an AI, turn on phone control, then speak or type a task. */
class MainActivity : Activity(), Agent.Listener {
    companion object {
        const val EXTRA_LISTEN = "listen"
        private const val MIC_REQUEST = 7
        private const val ACCENT = 0xffff6a2b.toInt()
        private const val INK = 0xfff4f4f5.toInt()
        private const val MUTED = 0xffa1a1aa.toInt()
        private const val CARD = 0xff18181b.toInt()
        private const val LINE = 0xff2a2a2e.toInt()
    }

    private val prefs by lazy { getSharedPreferences("openskydive", MODE_PRIVATE) }
    private lateinit var vendor: Spinner
    private lateinit var key: EditText
    private lateinit var model: EditText
    private lateinit var baseUrl: EditText
    private lateinit var controlStatus: TextView
    private lateinit var controlButton: Button
    private lateinit var micStatus: TextView
    private lateinit var micButton: Button
    private lateinit var task: EditText
    private lateinit var talk: Button
    private lateinit var run: Button
    private lateinit var status: TextView
    private lateinit var signInButton: Button
    private lateinit var freeKey: TextView
    private lateinit var account: TextView
    private val ui = kotlinx.coroutines.MainScope()
    private var signingIn = false
    private var recognizer: SpeechRecognizer? = null
    private var listenWhenReady = false

    private fun dp(v: Int) = (v * resources.displayMetrics.density).roundToInt()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        Accounts.init(this)
        window.statusBarColor = Color.BLACK
        setContentView(build())
        listenWhenReady = intent?.getBooleanExtra(EXTRA_LISTEN, false) == true
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        if (intent.getBooleanExtra(EXTRA_LISTEN, false)) listenWhenReady = true
    }

    override fun onResume() {
        super.onResume()
        refresh()
        if (listenWhenReady) { listenWhenReady = false; listen() }
    }

    override fun onPause() {
        save()
        super.onPause()
    }

    override fun onDestroy() {
        ui.cancel()
        Accounts.cancel()
        recognizer?.destroy()
        super.onDestroy()
    }

    // ---- Layout -----------------------------------------------------------

    private fun text(value: String, size: Float, color: Int = INK, bold: Boolean = false) = TextView(this).apply {
        text = value; textSize = size; setTextColor(color)
        if (bold) typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
    }

    private fun field(hint: String, password: Boolean = false) = EditText(this).apply {
        this.hint = hint; setHintTextColor(0xff71717a.toInt()); setTextColor(INK); textSize = 15f; isSingleLine = true
        inputType = if (password) InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD
            else InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS
        background = GradientDrawable().apply { setColor(0xff0f0f11.toInt()); cornerRadius = dp(12).toFloat(); setStroke(dp(1), LINE) }
        setPadding(dp(14), dp(12), dp(14), dp(12))
    }

    private fun button(label: String, primary: Boolean, click: () -> Unit) = Button(this).apply {
        text = label; isAllCaps = false; textSize = 15f
        setTextColor(if (primary) Color.BLACK else INK)
        background = GradientDrawable().apply {
            setColor(if (primary) INK else 0xff27272a.toInt()); cornerRadius = dp(14).toFloat()
        }
        minHeight = dp(48); setPadding(dp(18), 0, dp(18), 0)
        setOnClickListener { click() }
    }

    private fun card(vararg views: View) = LinearLayout(this).apply {
        orientation = LinearLayout.VERTICAL
        background = GradientDrawable().apply { setColor(CARD); cornerRadius = dp(18).toFloat(); setStroke(dp(1), LINE) }
        setPadding(dp(18), dp(16), dp(18), dp(18))
        views.forEach { addView(it, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(10) }) }
    }

    private fun spaced(view: View, top: Int = 14) = view.also {
        it.layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(top) }
    }

    private fun build(): View {
        vendor = Spinner(this).apply {
            adapter = ArrayAdapter(this@MainActivity, android.R.layout.simple_spinner_dropdown_item, Vendor.values().map { it.title })
            setSelection(Vendor.values().indexOfFirst { it.name == prefs.getString("vendor", Vendor.CHATGPT.name) }.coerceAtLeast(0))
            background = GradientDrawable().apply { setColor(0xff0f0f11.toInt()); cornerRadius = dp(12).toFloat(); setStroke(dp(1), LINE) }
            onItemSelectedListener = object : AdapterView.OnItemSelectedListener {
                override fun onItemSelected(p: AdapterView<*>?, v: View?, pos: Int, id: Long) {
                    val chosen = Vendor.values()[pos]
                    (v as? TextView)?.setTextColor(INK)
                    if (prefs.getString("vendor", null) != chosen.name) model.setText(chosen.defaultModel)
                    baseUrl.visibility = if (chosen.needsUrl) View.VISIBLE else View.GONE
                    key.visibility = if (chosen.signIn) View.GONE else View.VISIBLE
                    save(); refresh()
                }
                override fun onNothingSelected(p: AdapterView<*>?) {}
            }
        }
        key = field("API key", password = true).apply { setText(prefs.getString("key", "")) }
        model = field("Model").apply { setText(prefs.getString("model", Vendor.CHATGPT.defaultModel)) }
        account = text("", 13f, MUTED)
        signInButton = button("Sign in with ChatGPT", true) { signInOrOut() }
        baseUrl = field("Server URL, e.g. http://192.168.1.5:11434/v1").apply {
            setText(prefs.getString("url", "")); visibility = View.GONE
        }
        freeKey = text("Get a free Gemini key ›", 13f, ACCENT).apply {
            setOnClickListener { startActivity(Intent(Intent.ACTION_VIEW, Uri.parse("https://aistudio.google.com/apikey"))) }
        }

        controlStatus = text("", 13f, MUTED)
        controlButton = button("Turn on phone control", false) {
            startActivity(Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS))
        }
        micStatus = text("", 13f, MUTED)
        micButton = button("Allow microphone", false) { requestPermissions(arrayOf(Manifest.permission.RECORD_AUDIO), MIC_REQUEST) }

        task = EditText(this).apply {
            hint = "Open X and post: hello from my phone"; setHintTextColor(0xff71717a.toInt())
            setTextColor(INK); textSize = 16f; minLines = 2; gravity = Gravity.TOP
            imeOptions = EditorInfo.IME_ACTION_GO; setRawInputType(InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_CAP_SENTENCES)
            background = GradientDrawable().apply { setColor(0xff0f0f11.toInt()); cornerRadius = dp(14).toFloat(); setStroke(dp(1), LINE) }
            setPadding(dp(14), dp(12), dp(14), dp(12))
            setOnEditorActionListener { _, action, _ -> if (action == EditorInfo.IME_ACTION_GO) { start(); true } else false }
        }
        talk = button("Speak", false) { if (recognizer != null) stopListening() else listen() }
        run = button("Run", true) { if (Agent.running) Agent.stop() else start() }
        status = text("", 14f, MUTED).apply { setTextIsSelectable(true) }

        val actions = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            addView(talk, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply { marginEnd = dp(10) })
            addView(run, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
        }

        val column = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(20), dp(28), dp(20), dp(40))
            addView(text("OpenSkydive", 30f, INK, bold = true))
            addView(spaced(text("Tell your phone what to do. It looks at the screen and taps for you.", 15f, MUTED), 6))
            addView(spaced(card(text("1  Choose your AI", 17f, INK, true), vendor, signInButton, account, key, model, baseUrl, freeKey)))
            addView(spaced(card(text("2  Turn on phone control", 17f, INK, true), controlStatus, controlButton)))
            addView(spaced(card(text("3  Microphone", 17f, INK, true), micStatus, micButton)))
            addView(spaced(card(text("What should it do?", 17f, INK, true), task, actions, status), 20))
            addView(spaced(text("Your screen and request go to the AI you chose. Buttons like Send, Post, Delete and Pay wait for your OK unless you asked for them. Tap Stop on the pill at any time.", 12.5f, 0xff71717a.toInt()), 18))
        }
        return ScrollView(this).apply { setBackgroundColor(Color.BLACK); isFillViewport = true; addView(column) }
    }

    // ---- State --------------------------------------------------------------

    private fun config() = ProviderConfig(
        Vendor.values()[vendor.selectedItemPosition], model.text.toString(), key.text.toString(), baseUrl.text.toString())

    private fun save() {
        if (!::vendor.isInitialized) return
        prefs.edit().putString("vendor", Vendor.values()[vendor.selectedItemPosition].name)
            .putString("key", key.text.toString().trim()).putString("model", model.text.toString().trim())
            .putString("url", baseUrl.text.toString().trim()).apply()
    }

    private fun controlOn(): Boolean {
        val want = ComponentName(this, ControlService::class.java).flattenToString()
        val enabled = Settings.Secure.getString(contentResolver, Settings.Secure.ENABLED_ACCESSIBILITY_SERVICES).orEmpty()
        return enabled.split(':').any { it.equals(want, ignoreCase = true) }
    }

    private fun micOn() = checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED

    private fun refresh() {
        val v = Vendor.values()[vendor.selectedItemPosition]
        val signedIn = v == Vendor.CHATGPT && Accounts.chatGptSignedIn
        signInButton.visibility = if (v == Vendor.CHATGPT || v == Vendor.OPENROUTER) View.VISIBLE else View.GONE
        signInButton.isEnabled = !signingIn
        signInButton.text = when {
            signingIn -> "Finish signing in in your browser…"
            signedIn -> "Sign out of ChatGPT"
            v == Vendor.OPENROUTER -> "Sign in with OpenRouter"
            else -> "Sign in with ChatGPT"
        }
        account.visibility = if (v == Vendor.CHATGPT || v == Vendor.OPENROUTER) View.VISIBLE else View.GONE
        account.text = when {
            signedIn -> "✓ Signed in. Uses your ChatGPT Plus or Pro plan."
            v == Vendor.CHATGPT -> "Uses your ChatGPT Plus or Pro plan. No API key needed."
            key.text.isNotBlank() -> "✓ Key saved. Or sign in to create a new one."
            else -> "Sign in to create a key, or paste one below."
        }
        account.setTextColor(if (signedIn) 0xff4ade80.toInt() else MUTED)
        freeKey.visibility = if (v == Vendor.GEMINI) View.VISIBLE else View.GONE
        val on = controlOn()
        controlStatus.text = if (on) "✓ On. OpenSkydive can tap and type for you."
            else "In Accessibility, open Installed apps → OpenSkydive and turn it on."
        controlStatus.setTextColor(if (on) 0xff4ade80.toInt() else MUTED)
        controlButton.visibility = if (on) View.GONE else View.VISIBLE
        val mic = micOn()
        micStatus.text = if (mic) "✓ Ready. Tap Speak, or use the Quick Settings tile." else "Needed to speak tasks. You can also type."
        micStatus.setTextColor(if (mic) 0xff4ade80.toInt() else MUTED)
        micButton.visibility = if (mic) View.GONE else View.VISIBLE
        run.text = if (Agent.running) "Stop" else "Run"
    }

    override fun onRequestPermissionsResult(code: Int, perms: Array<out String>, results: IntArray) {
        super.onRequestPermissionsResult(code, perms, results)
        refresh()
    }

    // ---- Sign-in --------------------------------------------------------------

    private fun signInOrOut() {
        val v = Vendor.values()[vendor.selectedItemPosition]
        if (v == Vendor.CHATGPT && Accounts.chatGptSignedIn) { Accounts.signOut(); refresh(); return }
        signingIn = true; refresh()
        status.text = "Opening the sign-in page…"
        ui.launch {
            try {
                val newKey = Accounts.signIn(this@MainActivity, v)
                if (v == Vendor.OPENROUTER) key.setText(newKey)
                else {
                    val models = withContext(Dispatchers.IO) { runCatching { Accounts.chatGptModels() }.getOrDefault(emptyList()) }
                    val ids = models.map { it.first }
                    if (ids.isNotEmpty() && model.text.toString().trim() !in ids)
                        model.setText(ids.firstOrNull { it.startsWith("gpt-5") } ?: ids.first())
                    if (ids.isNotEmpty()) status.text = "Models on your plan: " + models.take(6).joinToString(", ") { it.second }
                }
                save()
                if (v == Vendor.OPENROUTER) status.text = "Signed in to OpenRouter. Key saved."
                else if (status.text.startsWith("Opening")) status.text = "Signed in to ChatGPT."
            } catch (e: Exception) {
                status.text = e.message ?: "Sign-in didn't finish. Try again."
            } finally {
                signingIn = false
                refresh()
                // Come back to the app if the browser is still in front.
                startActivity(Intent(this@MainActivity, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_REORDER_TO_FRONT))
            }
        }
    }

    // ---- Run ----------------------------------------------------------------

    private fun start() {
        save()
        val words = task.text.toString().trim()
        if (words.isEmpty()) { status.text = "Say or type a task first."; return }
        val cfg = config()
        if (cfg.vendor == Vendor.CHATGPT && !Accounts.chatGptSignedIn) { status.text = "Sign in with ChatGPT in step 1."; return }
        if (!cfg.ready) { status.text = "Add your AI key in step 1."; return }
        if (!controlOn() || ControlService.instance == null) { status.text = "Turn on phone control in step 2."; return }
        status.text = "Starting…"
        Agent.start(words, cfg, this)
        refresh()
        // Step out of the way so the AI sees the phone, not this screen.
        moveTaskToBack(true)
    }

    override fun status(message: String) { status.text = message }

    override fun finished(summary: String, ok: Boolean) {
        status.text = summary
        if (::run.isInitialized) run.text = "Run"
    }

    // ---- Voice ----------------------------------------------------------------

    private fun listen() {
        if (!micOn()) { requestPermissions(arrayOf(Manifest.permission.RECORD_AUDIO), MIC_REQUEST); return }
        if (!SpeechRecognizer.isRecognitionAvailable(this)) { status.text = "Speech recognition isn't available on this phone. Type the task instead."; return }
        recognizer?.destroy()
        val r = SpeechRecognizer.createSpeechRecognizer(this)
        recognizer = r
        talk.text = "Listening… tap to stop"
        status.text = "Listening…"
        r.setRecognitionListener(object : RecognitionListener {
            override fun onReadyForSpeech(params: Bundle?) {}
            override fun onBeginningOfSpeech() {}
            override fun onRmsChanged(rmsdB: Float) {}
            override fun onBufferReceived(buffer: ByteArray?) {}
            override fun onEndOfSpeech() { status.text = "Got it…" }
            override fun onEvent(eventType: Int, params: Bundle?) {}
            override fun onPartialResults(partial: Bundle?) {
                partial?.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION)?.firstOrNull()?.let { task.setText(it) }
            }
            override fun onResults(results: Bundle?) {
                val said = results?.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION)?.firstOrNull().orEmpty()
                stopListening()
                if (said.isNotBlank()) { task.setText(said); start() } else status.text = "Didn't catch that. Tap Speak and try again."
            }
            override fun onError(error: Int) {
                stopListening()
                status.text = when (error) {
                    SpeechRecognizer.ERROR_NO_MATCH, SpeechRecognizer.ERROR_SPEECH_TIMEOUT -> "Didn't catch that. Tap Speak and try again."
                    SpeechRecognizer.ERROR_INSUFFICIENT_PERMISSIONS -> "Allow the microphone in step 3."
                    SpeechRecognizer.ERROR_NETWORK, SpeechRecognizer.ERROR_NETWORK_TIMEOUT -> "Speech needs a connection on this phone. Type the task instead."
                    else -> "Speech stopped (code $error). Tap Speak to try again."
                }
            }
        })
        r.startListening(Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH).apply {
            putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)
            putExtra(RecognizerIntent.EXTRA_PARTIAL_RESULTS, true)
            putExtra(RecognizerIntent.EXTRA_PREFER_OFFLINE, true)
            // Wait a little longer before deciding you've finished, so a pause doesn't cut you off.
            putExtra(RecognizerIntent.EXTRA_SPEECH_INPUT_COMPLETE_SILENCE_LENGTH_MILLIS, 1800L)
            putExtra(RecognizerIntent.EXTRA_SPEECH_INPUT_POSSIBLY_COMPLETE_SILENCE_LENGTH_MILLIS, 1500L)
        })
    }

    private fun stopListening() {
        recognizer?.destroy()
        recognizer = null
        if (::talk.isInitialized) talk.text = "Speak"
    }
}
