package live.openskydive

import android.app.KeyguardManager
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.SystemClock
import android.speech.RecognitionListener
import android.speech.RecognizerIntent
import android.speech.SpeechRecognizer

object WakePhrase {
    // Recognisers write the name several ways.
    private val phrase = Regex("^(?:hey|hi|hay|ok|okay)\\s+(?:sky\\s*div(?:e|ing|er)|skydive)\\b\\s*", RegexOption.IGNORE_CASE)

    /** What follows "Hey Skydive": null when it wasn't said, "" when nothing followed it. */
    fun after(heard: String): String? {
        val text = heard.trim().replace(Regex("^(\\w+)[,.!]\\s*"), "$1 ")
        val m = phrase.find(text) ?: return null
        return text.substring(m.range.last + 1).trimStart(',', '.', '!', '?', ':', ' ').trim()
    }

    fun isStop(text: String) = text.trim().trimEnd('.', '!').lowercase() in setOf("stop", "cancel", "stop it")
}

/**
 * Listens for "Hey Skydive" while the phone is unlocked. Speech is recognised on the phone;
 * nothing is recorded or sent. A notification with Turn off stays up while the microphone is on.
 */
class WakeService : Service() {
    companion object {
        private const val CHANNEL = "wake"
        private const val STOP = "live.openskydive.WAKE_OFF"
        var running = false
            private set
        /** The app's own microphone button takes over while it is in use. */
        var paused = false
            set(value) { field = value; current?.let { if (value) it.quiet() else it.listenSoon(300) } }
        private var current: WakeService? = null

        fun supported(context: Context) = Build.VERSION.SDK_INT >= 31 && SpeechRecognizer.isOnDeviceRecognitionAvailable(context)
        fun start(context: Context) = context.startForegroundService(Intent(context, WakeService::class.java))
        fun stop(context: Context) { context.stopService(Intent(context, WakeService::class.java)) }
    }

    private val main = Handler(Looper.getMainLooper())
    private var recognizer: SpeechRecognizer? = null
    private var awakeUntil = 0L
    private var failures = 0
    private val screen = object : BroadcastReceiver() {
        override fun onReceive(c: Context, i: Intent) { if (i.action == Intent.ACTION_SCREEN_OFF) quiet() else listenSoon(300) }
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent?.action == STOP) { turnOff(); return START_NOT_STICKY }
        try {
            if (Build.VERSION.SDK_INT >= 30) startForeground(1, notification("Say “Hey Skydive”, then your task."), ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE)
        } catch (e: RuntimeException) { stopSelf(); return START_NOT_STICKY }
        if (!running) {
            running = true; current = this
            Accounts.init(this)
            registerReceiver(screen, IntentFilter().apply { addAction(Intent.ACTION_SCREEN_OFF); addAction(Intent.ACTION_USER_PRESENT) }, RECEIVER_FLAG)
            listenSoon(0)
        }
        return START_NOT_STICKY
    }

    override fun onDestroy() {
        quiet()
        if (running) runCatching { unregisterReceiver(screen) }
        running = false; if (current === this) current = null
        super.onDestroy()
    }

    private fun turnOff() {
        Prefs.of(this).edit().putBoolean("wake", false).apply()
        stopSelf()
    }

    private fun notification(message: String): Notification {
        val nm = getSystemService(NotificationManager::class.java)
        nm.createNotificationChannel(NotificationChannel(CHANNEL, "Hey Skydive", NotificationManager.IMPORTANCE_LOW))
        val open = PendingIntent.getActivity(this, 1, Intent(this, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE)
        val off = PendingIntent.getService(this, 2, Intent(this, WakeService::class.java).setAction(STOP), PendingIntent.FLAG_IMMUTABLE)
        return Notification.Builder(this, CHANNEL).setSmallIcon(R.drawable.ic_tile).setContentTitle("Microphone is on")
            .setContentText(message).setContentIntent(open).setOngoing(true)
            .addAction(Notification.Action.Builder(null, "Turn off", off).build()).build()
    }

    fun quiet() {
        main.removeCallbacksAndMessages(null)
        recognizer?.destroy(); recognizer = null
    }

    fun listenSoon(ms: Long) {
        main.removeCallbacksAndMessages(null)
        main.postDelayed(::listen, ms)
    }

    private fun locked() = getSystemService(KeyguardManager::class.java).isKeyguardLocked

    private fun listen() {
        // Unlocking starts it again.
        if (!running || paused || locked() || Build.VERSION.SDK_INT < 31) return
        recognizer?.destroy()
        val r = SpeechRecognizer.createOnDeviceSpeechRecognizer(this)
        recognizer = r
        r.setRecognitionListener(object : RecognitionListener {
            override fun onReadyForSpeech(params: Bundle?) {}
            override fun onBeginningOfSpeech() {}
            override fun onRmsChanged(rmsdB: Float) {}
            override fun onBufferReceived(buffer: ByteArray?) {}
            override fun onEndOfSpeech() {}
            override fun onEvent(eventType: Int, params: Bundle?) {}
            override fun onPartialResults(partial: Bundle?) {}
            override fun onResults(results: Bundle?) {
                failures = 0
                heard(results?.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION).orEmpty())
                listenSoon(200)
            }
            override fun onError(error: Int) {
                when (error) {
                    SpeechRecognizer.ERROR_NO_MATCH, SpeechRecognizer.ERROR_SPEECH_TIMEOUT -> { failures = 0; listenSoon(250) }
                    // Something else may be using the microphone. Wait longer each time, then give up.
                    else -> if (++failures > 6) {
                        turnOff()
                        ControlService.instance?.let { it.showPill("“Hey Skydive” turned off: speech isn't working on this phone (code $error).", Phase.STOPPED); it.hidePillLater(6000) }
                    } else listenSoon(1000L * failures * failures)
                }
            }
        })
        r.startListening(Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH)
            .putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)
            .putExtra(RecognizerIntent.EXTRA_PREFER_OFFLINE, true))
    }

    private fun heard(options: List<String>) {
        val called = options.firstNotNullOfOrNull(WakePhrase::after)
        val awake = SystemClock.elapsedRealtime() < awakeUntil
        awakeUntil = 0
        val task = called ?: options.firstOrNull()?.takeIf { awake } ?: return
        val ax = ControlService.instance
        if (task.isBlank()) {
            awakeUntil = SystemClock.elapsedRealtime() + 8000
            ax?.showPill("I'm listening.", Phase.LISTENING); ax?.hidePillLater(8000)
            return
        }
        if (Agent.running) { if (WakePhrase.isStop(task)) Agent.stop(); return }
        if (WakePhrase.isStop(task) || locked()) return
        if (ax == null) return
        val taught = Routines.teach(task)
        if (taught != null) {
            Routines.save(this, Routines.with(Routines.load(this), taught))
            ax.showPill("Saved. Say “${taught.phrase}” to run it.", Phase.DONE); ax.hidePillLater(4000)
            return
        }
        Agent.start(task, Prefs.config(this), object : Agent.Listener {
            override fun status(message: String) {}
            override fun finished(summary: String, ok: Boolean) {}
        })
    }
}

private val RECEIVER_FLAG = if (Build.VERSION.SDK_INT >= 33) Context.RECEIVER_NOT_EXPORTED else 0
