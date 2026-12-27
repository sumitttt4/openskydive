package live.openskydive

import android.Manifest
import android.app.Activity
import android.app.AlertDialog
import android.content.ComponentName
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Color
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.Settings
import android.speech.RecognitionListener
import android.speech.RecognizerIntent
import android.speech.SpeechRecognizer
import android.text.InputType
import android.text.TextUtils
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.WindowInsets
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputMethodManager
import android.widget.AdapterView
import android.widget.ArrayAdapter
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.HorizontalScrollView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.Spinner
import android.widget.Switch
import android.widget.TextView
import android.window.OnBackInvokedCallback
import android.window.OnBackInvokedDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** Home: tap the orb and speak, or type. Settings: the AI, permissions, "Hey Skydive" and routines. */
class MainActivity : Activity(), Agent.Listener {
    companion object {
        const val EXTRA_LISTEN = "listen"
        const val EXTRA_SETTINGS = "settings"
        private const val MIC_REQUEST = 7
        private const val WAKE_REQUEST = 8
        private const val PROMPT = "What should I do?"
    }

    private val ui by lazy { Ui(this) }
    private val work = kotlinx.coroutines.MainScope()
    private lateinit var root: FrameLayout
    private lateinit var home: View
    private lateinit var settings: ScrollView
    // Home
    private lateinit var orb: OrbView
    private lateinit var headline: TextView
    private lateinit var detail: TextView
    private lateinit var setup: LinearLayout
    private lateinit var setupText: TextView
    private lateinit var setupButton: TextView
    private lateinit var chips: LinearLayout
    private lateinit var task: EditText
    private lateinit var run: TextView
    // Settings
    private lateinit var vendor: Spinner
    private lateinit var key: EditText
    private lateinit var model: EditText
    private lateinit var baseUrl: EditText
    private lateinit var signInButton: TextView
    private lateinit var freeKey: TextView
    private lateinit var note: TextView
    private lateinit var controlStatus: TextView
    private lateinit var controlButton: TextView
    private lateinit var micStatus: TextView
    private lateinit var micButton: TextView
    private lateinit var wake: Switch
    private lateinit var wakeStatus: TextView
    private lateinit var wakeName: EditText
    private lateinit var wakeNameNote: TextView
    private lateinit var routineList: LinearLayout

    private var signingIn = false
    private var recognizer: SpeechRecognizer? = null
    private var listenWhenReady = false
    private var backCallback: Any? = null

    private fun dp(v: Int) = ui.dp(v)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        Accounts.init(this)
        window.setDecorFitsSystemWindows(false)
        setContentView(build())
        read(intent)
        if (savedInstanceState?.getBoolean(EXTRA_SETTINGS) == true) showSettings(true)
    }

    override fun onSaveInstanceState(out: Bundle) {
        super.onSaveInstanceState(out)
        out.putBoolean(EXTRA_SETTINGS, settings.visibility == View.VISIBLE)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        read(intent)
    }

    private fun read(intent: Intent?) {
        if (intent?.getBooleanExtra(EXTRA_LISTEN, false) == true) { showSettings(false); listenWhenReady = true }
        if (intent?.getBooleanExtra(EXTRA_SETTINGS, false) == true) showSettings(true)
    }

    override fun onResume() {
        super.onResume()
        refresh()
        if (Prefs.of(this).getBoolean("wake", false) && !WakeService.running && micOn() && WakeService.supported(this)) WakeService.start(this)
        if (listenWhenReady) { listenWhenReady = false; listen() }
    }

    override fun onPause() {
        save()
        // The microphone never stays on behind another app, except for "Hey Skydive".
        if (recognizer != null) { stopListening(); idle() }
        super.onPause()
    }

    override fun onDestroy() {
        work.cancel()
        Accounts.cancel()
        stopListening()
        super.onDestroy()
    }

    // ---- Home -------------------------------------------------------------

    private fun column(vararg views: View) = LinearLayout(this).apply {
        orientation = LinearLayout.VERTICAL
        views.forEach { addView(it) }
    }

    private fun size(w: Int, h: Int, weight: Float = 0f, top: Int = 0) =
        LinearLayout.LayoutParams(w, h, weight).apply { topMargin = dp(top) }

    private fun build(): View {
        home = buildHome()
        settings = buildSettings()
        settings.visibility = View.GONE
        root = FrameLayout(this).apply {
            setBackgroundColor(Color.BLACK)
            addView(home); addView(settings)
            setOnApplyWindowInsetsListener { v, insets ->
                val bars = insets.getInsets(WindowInsets.Type.systemBars() or WindowInsets.Type.displayCutout() or WindowInsets.Type.ime())
                v.setPadding(bars.left, bars.top, bars.right, bars.bottom)
                WindowInsets.CONSUMED
            }
        }
        return root
    }

    private fun buildHome(): View {
        val header = LinearLayout(this).apply {
            gravity = Gravity.CENTER_VERTICAL
            addView(ui.text("OpenSkydive", 18f, Ui.INK, 700), size(0, WRAP_CONTENT, 1f))
            addView(ui.pillButton("Settings", Color.TRANSPARENT, Ui.MUTED) { showSettings(true) }, size(WRAP_CONTENT, dp(48)))
            setPadding(dp(24), dp(6), dp(8), 0)
        }
        orb = OrbView(this).apply {
            contentDescription = "Speak a task"; isFocusable = true
            accessibilityDelegate = ui.asButton
            foreground = ui.tappable(Color.TRANSPARENT, 200)
            setOnClickListener {
                when { recognizer != null -> { stopListening(); idle() }; Agent.running -> Agent.stop(); else -> listen() }
            }
        }
        headline = ui.text(PROMPT, 28f, Ui.INK, 600).apply {
            gravity = Gravity.CENTER; maxLines = 5; ellipsize = TextUtils.TruncateAt.END; letterSpacing = -0.02f
            setLineSpacing(0f, 1.05f); accessibilityLiveRegion = View.ACCESSIBILITY_LIVE_REGION_POLITE
        }
        detail = ui.text("", 15f, Ui.MUTED).apply { gravity = Gravity.CENTER; maxLines = 5; ellipsize = TextUtils.TruncateAt.END }
        // The orb takes whatever room is left, so it shrinks for the keyboard and small phones.
        val stage = column(orb, headline, detail).apply { gravity = Gravity.CENTER; setPadding(dp(32), 0, dp(32), 0) }
        headline.layoutParams = size(MATCH_PARENT, WRAP_CONTENT, top = 28)
        detail.layoutParams = size(MATCH_PARENT, WRAP_CONTENT, top = 10)
        orb.layoutParams = size(dp(216), dp(216))
        stage.addOnLayoutChangeListener { _, _, t, _, b, _, ot, _, ob ->
            if (b - t != ob - ot) {
                val fit = (b - t - dp(150)).coerceIn(dp(56), dp(216))
                if (orb.layoutParams.height != fit) orb.post { orb.layoutParams = size(fit, fit) }
            }
        }

        setupText = ui.text("", 15f, Ui.INK, 600)
        setupButton = ui.pillButton("", Ui.INK, Color.BLACK) { nextSetup() }
        setup = LinearLayout(this).apply {
            gravity = Gravity.CENTER_VERTICAL
            background = ui.shape(Ui.RAISED, 24); setPadding(dp(18), dp(10), dp(10), dp(10))
            addView(setupText, size(0, WRAP_CONTENT, 1f).apply { marginEnd = dp(12) })
            addView(setupButton, size(WRAP_CONTENT, dp(44)))
        }
        chips = LinearLayout(this).apply { setPadding(dp(16), 0, dp(8), 0) }
        val chipRow = HorizontalScrollView(this).apply { isHorizontalScrollBarEnabled = false; addView(chips) }

        task = ui.style(EditText(this), 16f, Ui.INK, 500).apply {
            hint = "Or type a task"; setHintTextColor(0xff929292.toInt()); background = null
            imeOptions = EditorInfo.IME_ACTION_GO; maxLines = 4
            setRawInputType(InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_CAP_SENTENCES)
            setPadding(dp(18), dp(12), dp(8), dp(12))
            setOnEditorActionListener { _, action, _ -> if (action == EditorInfo.IME_ACTION_GO) { start(); true } else false }
        }
        run = ui.pillButton("Run", Ui.INK, Color.BLACK) { if (Agent.running) Agent.stop() else start() }
        val composer = LinearLayout(this).apply {
            gravity = Gravity.CENTER_VERTICAL
            background = ui.shape(Color.BLACK, 28, Ui.LINE); setPadding(0, dp(5), dp(5), dp(5))
            addView(task, size(0, WRAP_CONTENT, 1f)); addView(run, size(WRAP_CONTENT, dp(44)))
        }
        return column().apply {
            addView(header)
            addView(stage, size(MATCH_PARENT, 0, 1f))
            addView(setup, size(MATCH_PARENT, WRAP_CONTENT).apply { marginStart = dp(16); marginEnd = dp(16) })
            addView(chipRow, size(MATCH_PARENT, WRAP_CONTENT, top = 12))
            addView(composer, size(MATCH_PARENT, WRAP_CONTENT, top = 12).apply { marginStart = dp(16); marginEnd = dp(16); bottomMargin = dp(16) })
        }
    }

    private fun show(phase: Phase, head: String, more: String = "") {
        orb.phase = phase
        headline.text = head; detail.text = more
        headline.textSize = if (head.length > 60) 20f else 28f
        detail.visibility = if (more.isEmpty()) View.GONE else View.VISIBLE
        orb.contentDescription = when { recognizer != null -> "Stop listening"; Agent.running -> "Stop the task"; else -> "Speak a task" }
    }

    private fun idle() = show(Phase.IDLE, PROMPT, "Tap the orb and say it.")

    /** The first thing still missing, with the button that fixes it. */
    private fun missing(): Pair<String, String>? = when {
        !Prefs.aiReady(this) -> "Connect the AI that will do the work" to "Connect"
        !controlOn() -> "Let OpenSkydive tap and type for you" to "Turn on"
        !micOn() -> "Allow the microphone to speak tasks" to "Allow"
        else -> null
    }

    private fun nextSetup() {
        when {
            !Prefs.aiReady(this) -> showSettings(true)
            !controlOn() -> openAccessibility()
            else -> requestPermissions(arrayOf(Manifest.permission.RECORD_AUDIO), MIC_REQUEST)
        }
    }

    private fun openAccessibility() = startActivity(Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS))

    // ---- Settings -----------------------------------------------------------

    private fun field(hint: String, password: Boolean = false) = ui.style(EditText(this), 16f, Ui.INK, 500).apply {
        this.hint = hint; setHintTextColor(0xff929292.toInt()); isSingleLine = true
        inputType = if (password) InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD
            else InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS
        // Password fields switch to a monospace face unless told otherwise.
        ui.style(this, 16f, Ui.INK, 500)
        background = ui.shape(Color.BLACK, 14, Ui.LINE); setPadding(dp(16), dp(13), dp(16), dp(13))
    }

    private fun wide(label: String, primary: Boolean, click: () -> Unit) =
        ui.pillButton(label, if (primary) Ui.INK else Ui.RAISED, if (primary) Color.BLACK else Ui.INK, click)
            .apply { minHeight = dp(48) }

    private fun section(title: String, vararg views: View) = column().apply {
        setPadding(dp(24), dp(30), dp(24), 0)
        addView(ui.text(title, 20f, Ui.INK, 700).apply { isAccessibilityHeading = true })
        views.forEach { addView(it, size(MATCH_PARENT, WRAP_CONTENT, top = 12)) }
    }

    private fun buildSettings(): ScrollView {
        val prefs = Prefs.of(this)
        vendor = Spinner(this).apply {
            contentDescription = "AI"
            adapter = object : ArrayAdapter<String>(this@MainActivity, android.R.layout.simple_spinner_dropdown_item, Vendor.values().map { it.title }) {
                override fun getView(p: Int, v: View?, g: android.view.ViewGroup) = super.getView(p, v, g).also {
                    ui.style(it as TextView, 16f, Ui.INK, 600)
                    it.setCompoundDrawablesRelativeWithIntrinsicBounds(0, 0, android.R.drawable.arrow_down_float, 0); it.setPaddingRelative(dp(16), 0, dp(16), 0)
                    it.layoutParams = android.widget.AbsListView.LayoutParams(MATCH_PARENT, dp(50))
                }
                override fun getDropDownView(p: Int, v: View?, g: android.view.ViewGroup) = super.getDropDownView(p, v, g).also { ui.style(it as TextView, 16f, Ui.INK, 500) }
            }
            setSelection(Prefs.vendor(this@MainActivity).ordinal)
            setPopupBackgroundDrawable(ui.shape(Ui.RAISED, 16))
            background = ui.shape(Color.BLACK, 14, Ui.LINE); minimumHeight = dp(50)
            onItemSelectedListener = object : AdapterView.OnItemSelectedListener {
                override fun onItemSelected(p: AdapterView<*>?, v: View?, pos: Int, id: Long) {
                    val chosen = Vendor.values()[pos]
                    if (Prefs.vendor(this@MainActivity) != chosen) { model.setText(chosen.defaultModel); note.text = "" }
                    save(); refresh()
                }
                override fun onNothingSelected(p: AdapterView<*>?) {}
            }
        }
        key = field("API key", password = true).apply { setText(prefs.getString("key", "")) }
        model = field("Model").apply { setText(Prefs.config(this@MainActivity).model) }
        baseUrl = field("Server URL, e.g. http://192.168.1.5:11434/v1").apply { setText(prefs.getString("url", "")) }
        signInButton = wide("", true) { signInOrOut() }
        note = ui.text("", 14f, Ui.MUTED)
        freeKey = ui.text("Get a free Gemini key", 15f, Ui.BLUE, 600).apply {
            gravity = Gravity.CENTER_VERTICAL; minHeight = dp(48); isClickable = true; isFocusable = true; accessibilityDelegate = ui.asButton
            setOnClickListener { startActivity(Intent(Intent.ACTION_VIEW, Uri.parse("https://aistudio.google.com/apikey"))) }
        }
        controlStatus = ui.text("", 15f, Ui.MUTED)
        controlButton = wide("Turn on phone control", false) { openAccessibility() }
        micStatus = ui.text("", 15f, Ui.MUTED)
        micButton = wide("Allow microphone", false) { requestPermissions(arrayOf(Manifest.permission.RECORD_AUDIO), MIC_REQUEST) }

        wake = ui.style(Switch(this), 16f, Ui.INK, 600).apply {
            text = "Listen for “Hey ${WakePhrase.name(this@MainActivity)}”"; minHeight = dp(48)
            isChecked = prefs.getBoolean("wake", false)
            setOnCheckedChangeListener { _, on -> setWake(on) }
        }
        wakeStatus = ui.text("", 15f, Ui.MUTED)
        wakeName = field(WakePhrase.DEFAULT).apply {
            contentDescription = "Name to call"
            setText(prefs.getString("wakeName", ""))
            setOnFocusChangeListener { _, focused -> if (!focused) saveWakeName() }
        }
        wakeNameNote = ui.text("", 15f, Ui.MUTED)
        routineList = column()

        val header = LinearLayout(this).apply {
            gravity = Gravity.CENTER_VERTICAL; setPadding(dp(24), dp(6), dp(8), 0)
            addView(ui.text("Settings", 18f, Ui.INK, 700), size(0, WRAP_CONTENT, 1f))
            addView(ui.pillButton("Done", Color.TRANSPARENT, Ui.BLUE) { showSettings(false) }, size(WRAP_CONTENT, dp(48)))
        }
        return ScrollView(this).apply {
            setBackgroundColor(Color.BLACK)
            addView(column(header,
                section("Your AI", vendor, signInButton, note, key, model, baseUrl, freeKey),
                section("Phone control", controlStatus, controlButton),
                section("Voice", micStatus, micButton, wake, wakeStatus,
                    ui.text("Name to call", 14f, Ui.MUTED, 600), wakeName, wakeNameNote),
                section("Routines", ui.text("One phrase, several steps. Say “When I say good morning, open Mail then Calendar”, or add one here.", 15f, Ui.MUTED),
                    routineList, wide("Add routine", false) { editRoutine(null) }),
                section("Privacy", ui.text("While a task runs, your screen and request go to the AI you chose. Password boxes and visible keys are blacked out, and tasks stop on banks, payment pages and password managers.\n\nSend, Post, Delete and Pay wait for your OK unless your own words asked for them.", 15f, Ui.MUTED))
                    .apply { setPadding(paddingLeft, paddingTop, paddingRight, dp(48)) },
            ))
        }
    }

    private fun showSettings(on: Boolean) {
        if (!on) { save(); getSystemService(InputMethodManager::class.java).hideSoftInputFromWindow(root.windowToken, 0) }
        settings.visibility = if (on) View.VISIBLE else View.GONE
        home.visibility = if (on) View.GONE else View.VISIBLE
        if (Build.VERSION.SDK_INT >= 33) {
            (backCallback as? OnBackInvokedCallback)?.let(onBackInvokedDispatcher::unregisterOnBackInvokedCallback)
            backCallback = if (on) OnBackInvokedCallback { showSettings(false) }.also {
                onBackInvokedDispatcher.registerOnBackInvokedCallback(OnBackInvokedDispatcher.PRIORITY_DEFAULT, it)
            } else null
        }
        refresh()
    }

    // Android 13 and later use the callback registered in showSettings.
    @android.annotation.SuppressLint("GestureBackNavigation")
    @Deprecated("Used below Android 13 only")
    override fun onBackPressed() {
        @Suppress("DEPRECATION")
        if (settings.visibility == View.VISIBLE) showSettings(false) else super.onBackPressed()
    }

    private fun setWake(on: Boolean) {
        if (on && !micOn()) {
            wake.isChecked = false
            requestPermissions(arrayOf(Manifest.permission.RECORD_AUDIO), WAKE_REQUEST)
            return
        }
        Prefs.of(this).edit().putBoolean("wake", on).apply()
        if (on) {
            // The notification is how you see that the microphone is on.
            if (Build.VERSION.SDK_INT >= 33 && checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED)
                requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), 0)
            WakeService.start(this)
        } else WakeService.stop(this)
    }

    private fun editRoutine(old: Routine?) {
        val phrase = field("Good morning").apply { setText(old?.phrase); contentDescription = "When I say" }
        val steps = ui.style(EditText(this), 16f, Ui.INK, 500).apply {
            hint = "Open Mail\nOpen Calendar"; setHintTextColor(0xff929292.toInt()); minLines = 3; gravity = Gravity.TOP
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_MULTI_LINE or InputType.TYPE_TEXT_FLAG_CAP_SENTENCES
            background = ui.shape(Color.BLACK, 14, Ui.LINE); setPadding(dp(16), dp(13), dp(16), dp(13))
            setText(old?.steps?.joinToString("\n")); contentDescription = "Do this"
        }
        val form = column(ui.text("When I say", 14f, Ui.MUTED, 600), phrase, ui.text("Do this, one step per line", 14f, Ui.MUTED, 600), steps)
        phrase.layoutParams = size(MATCH_PARENT, WRAP_CONTENT, top = 6)
        form.getChildAt(2).layoutParams = size(MATCH_PARENT, WRAP_CONTENT, top = 16)
        steps.layoutParams = size(MATCH_PARENT, WRAP_CONTENT, top = 6)
        form.setPadding(dp(24), dp(16), dp(24), dp(4))
        val others = Routines.load(this).filter { it != old }
        val dialog = AlertDialog.Builder(this).setTitle(if (old == null) "New routine" else "Edit routine").setView(ScrollView(this).apply { addView(form) })
            .setPositiveButton("Save", null).setNegativeButton("Cancel", null)
        if (old != null) dialog.setNeutralButton("Delete") { _, _ -> Routines.save(this, others); refresh() }
        val shown = dialog.show()
        shown.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener {
            val list = Routines.steps(steps.text.toString())
            if (Routines.normalize(phrase.text.toString()).isEmpty()) phrase.error = "Add the words you'll say."
            else if (list.isEmpty()) steps.error = "Add at least one step."
            else { Routines.save(this, Routines.with(others, Routine(phrase.text.toString().trim(), list))); shown.dismiss(); refresh() }
        }
    }

    // ---- State --------------------------------------------------------------

    private fun saveWakeName() {
        val name = wakeName.text.toString().trim().replace(Regex("\\s+"), " ")
        val issue = if (name.isEmpty()) null else WakePhrase.issue(name)
        if (issue == null && name != Prefs.of(this).getString("wakeName", "")) {
            Prefs.of(this).edit().putString("wakeName", name).apply()
            // Refresh the notification, which says what to call.
            if (WakeService.running) WakeService.start(this)
        }
        wakeNameNote.text = issue ?: "Uncommon names of two or more syllables work best. “Hey Skydive” always works too."
        wake.text = "Listen for “Hey ${WakePhrase.name(this)}”"
    }

    private fun save() {
        if (!::vendor.isInitialized) return
        saveWakeName()
        Prefs.of(this).edit().putString("vendor", Vendor.values()[vendor.selectedItemPosition].name)
            .putString("key", key.text.toString().trim()).putString("model", model.text.toString().trim())
            .putString("url", baseUrl.text.toString().trim()).apply()
    }

    private fun controlOn(): Boolean {
        val want = ComponentName(this, ControlService::class.java).flattenToString()
        val enabled = Settings.Secure.getString(contentResolver, Settings.Secure.ENABLED_ACCESSIBILITY_SERVICES).orEmpty()
        return enabled.split(':').any { it.equals(want, ignoreCase = true) }
    }

    private fun micOn() = checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED

    private fun View.shownIf(on: Boolean) { visibility = if (on) View.VISIBLE else View.GONE }

    private fun refresh() {
        val v = Vendor.values()[vendor.selectedItemPosition]
        val signedIn = v == Vendor.CHATGPT && Accounts.chatGptSignedIn
        signInButton.shownIf(v == Vendor.CHATGPT || v == Vendor.OPENROUTER)
        signInButton.isEnabled = !signingIn
        signInButton.text = when {
            signingIn -> "Finish signing in in your browser…"
            signedIn -> "Sign out of ChatGPT"
            v == Vendor.OPENROUTER -> "Sign in with OpenRouter"
            else -> "Sign in with ChatGPT"
        }
        if (note.text.isEmpty()) note.text = when {
            signedIn -> "Signed in. Uses your ChatGPT Plus or Pro plan."
            v == Vendor.CHATGPT -> "Uses your ChatGPT Plus or Pro plan. No API key needed."
            v == Vendor.OPENROUTER -> "Sign in to create a key, or paste one below."
            else -> ""
        }
        note.shownIf(note.text.isNotEmpty())
        key.shownIf(!v.signIn); baseUrl.shownIf(v.needsUrl); freeKey.shownIf(v == Vendor.GEMINI)

        val control = controlOn(); val mic = micOn()
        controlStatus.text = if (control) "On. OpenSkydive can tap and type for you."
            else "Off. In Accessibility, open Installed apps, choose OpenSkydive and turn it on."
        controlStatus.setTextColor(if (control) Ui.GOOD else Ui.MUTED)
        controlButton.shownIf(!control)
        micStatus.text = if (mic) "Microphone allowed. You can also add the Speak to OpenSkydive tile to Quick Settings." else "Needed to speak tasks. You can still type them."
        micButton.shownIf(!mic)
        val canWake = WakeService.supported(this)
        wake.isEnabled = canWake; wakeName.isEnabled = canWake
        if (wakeNameNote.text.isEmpty()) saveWakeName()
        if (wake.isChecked != Prefs.of(this).getBoolean("wake", false)) wake.isChecked = !wake.isChecked
        wakeStatus.text = if (canWake) "The microphone stays on while the phone is unlocked and uses more battery. Speech is recognised on this phone. Anyone nearby can say it."
            else "This phone can't recognise speech by itself, so this isn't available. It needs Android 12 or later with offline speech."

        val saved = Routines.load(this)
        chips.removeAllViews()
        saved.forEach { r ->
            chips.addView(ui.pillButton(r.phrase, Ui.RAISED, Ui.INK) { if (!Agent.running) { task.setText(r.phrase); start() } }
                .apply { contentDescription = "Run ${r.phrase}" }, size(WRAP_CONTENT, dp(44)).apply { marginEnd = dp(8) })
        }
        (chips.parent as View).shownIf(saved.isNotEmpty())
        routineList.removeAllViews()
        saved.forEach { r ->
            routineList.addView(column(ui.text(r.phrase, 16f, Ui.INK, 700), ui.text(r.steps.joinToString(", then "), 15f, Ui.MUTED)).apply {
                setPadding(0, dp(10), 0, dp(10)); isClickable = true; isFocusable = true; accessibilityDelegate = ui.asButton
                contentDescription = "Edit ${r.phrase}"; setOnClickListener { editRoutine(r) }
            })
        }
        routineList.shownIf(saved.isNotEmpty())

        val need = missing()
        setup.shownIf(need != null && !Agent.running)
        need?.let { setupText.text = it.first; setupButton.text = it.second }
        run.text = if (Agent.running) "Stop" else "Run"
        if (!Agent.running && recognizer == null && orb.phase in setOf(Phase.IDLE, Phase.LISTENING)) idle()
    }

    override fun onRequestPermissionsResult(code: Int, perms: Array<out String>, results: IntArray) {
        super.onRequestPermissionsResult(code, perms, results)
        if (code == WAKE_REQUEST && micOn()) wake.isChecked = true
        refresh()
    }

    // ---- Sign-in --------------------------------------------------------------

    private fun signInOrOut() {
        val v = Vendor.values()[vendor.selectedItemPosition]
        if (v == Vendor.CHATGPT && Accounts.chatGptSignedIn) { Accounts.signOut(); note.text = ""; refresh(); return }
        signingIn = true; refresh()
        note.text = "Opening the sign-in page…"
        work.launch {
            try {
                val newKey = Accounts.signIn(this@MainActivity, v)
                if (v == Vendor.OPENROUTER) key.setText(newKey)
                else {
                    val models = withContext(Dispatchers.IO) { runCatching { Accounts.chatGptModels() }.getOrDefault(emptyList()) }
                    val ids = models.map { it.first }
                    if (ids.isNotEmpty() && model.text.toString().trim() !in ids)
                        model.setText(ids.firstOrNull { it.startsWith("gpt-5") } ?: ids.first())
                    if (ids.isNotEmpty()) note.text = "Models on your plan: " + models.take(6).joinToString(", ") { it.second }
                }
                save()
                if (v == Vendor.OPENROUTER) note.text = "Signed in to OpenRouter. Key saved."
                else if (note.text.startsWith("Opening")) note.text = "Signed in to ChatGPT."
            } catch (e: Exception) {
                note.text = e.message ?: "Sign-in didn't finish. Try again."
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
        if (words.isEmpty()) { show(Phase.IDLE, PROMPT, "Say or type a task first."); return }
        val taught = Routines.teach(words)
        if (taught != null) {
            Routines.save(this, Routines.with(Routines.load(this), taught))
            task.setText(""); refresh()
            show(Phase.DONE, "Saved “${taught.phrase}”", taught.steps.joinToString(", then "))
            return
        }
        val steps = Routines.match(words, Routines.load(this))?.steps ?: listOf(words)
        // Steps that only open apps don't need the AI.
        if (steps.any { Routines.appToOpen(it) == null } && !Prefs.aiReady(this)) { show(Phase.ASKING, "Connect an AI first", "It works out where to tap. Choose one in Settings."); return }
        if (!controlOn() || ControlService.instance == null) { show(Phase.ASKING, "Turn on phone control first", "Without it OpenSkydive can't tap or type."); return }
        getSystemService(InputMethodManager::class.java).hideSoftInputFromWindow(root.windowToken, 0)
        Agent.start(words, Prefs.config(this), this)
        show(Phase.ACTING, words, "Starting…")
        task.setText("")
        refresh()
        // Step out of the way so the AI sees the phone, not this screen.
        moveTaskToBack(true)
    }

    override fun status(message: String) { show(Phase.ACTING, headline.text.toString(), message) }

    override fun finished(summary: String, ok: Boolean) {
        show(if (ok) Phase.DONE else Phase.FAILED, summary, if (ok) "Tap the orb for the next task." else "")
        refresh()
    }

    // ---- Voice ----------------------------------------------------------------

    private fun missed() = show(Phase.IDLE, "Didn't catch that", "Tap the orb and say it again.")

    private fun listen() {
        if (!micOn()) { requestPermissions(arrayOf(Manifest.permission.RECORD_AUDIO), MIC_REQUEST); return }
        if (!SpeechRecognizer.isRecognitionAvailable(this)) { show(Phase.FAILED, "No speech on this phone", "Type the task instead."); return }
        WakeService.paused = true
        recognizer?.destroy()
        val r = SpeechRecognizer.createSpeechRecognizer(this)
        recognizer = r
        show(Phase.LISTENING, "Listening…", "Tap the orb to stop.")
        r.setRecognitionListener(object : RecognitionListener {
            override fun onReadyForSpeech(params: Bundle?) {}
            override fun onBeginningOfSpeech() {}
            override fun onRmsChanged(rmsdB: Float) { orb.level = rmsdB / 10f }
            override fun onBufferReceived(buffer: ByteArray?) {}
            override fun onEndOfSpeech() { orb.phase = Phase.THINKING }
            override fun onEvent(eventType: Int, params: Bundle?) {}
            override fun onPartialResults(partial: Bundle?) {
                partial?.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION)?.firstOrNull()?.takeIf { it.isNotBlank() }
                    ?.let { show(Phase.LISTENING, it) }
            }
            override fun onResults(results: Bundle?) {
                val said = results?.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION)?.firstOrNull().orEmpty()
                stopListening()
                if (said.isNotBlank()) { task.setText(said); start() } else missed()
            }
            override fun onError(error: Int) {
                stopListening()
                when (error) {
                    SpeechRecognizer.ERROR_NO_MATCH, SpeechRecognizer.ERROR_SPEECH_TIMEOUT -> missed()
                    SpeechRecognizer.ERROR_INSUFFICIENT_PERMISSIONS -> show(Phase.FAILED, "Allow the microphone first", "You can do that in Settings.")
                    SpeechRecognizer.ERROR_NETWORK, SpeechRecognizer.ERROR_NETWORK_TIMEOUT -> show(Phase.FAILED, "Speech needs a connection", "Type the task instead.")
                    else -> show(Phase.FAILED, "Speech stopped", "Code $error. Tap the orb to try again.")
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
        if (recognizer == null) return
        recognizer?.destroy()
        recognizer = null
        orb.level = 0f
        WakeService.paused = false
    }
}
