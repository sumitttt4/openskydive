package live.openskydive

import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull

/** Runs one spoken or typed task: look at the screen, ask the AI, act, repeat. */
object Agent {
    interface Listener {
        fun status(message: String)
        fun finished(summary: String, ok: Boolean)
    }

    private const val PRIVATE =
        "Stopped: this screen is private (a password manager, bank or payment page). It was not shared."

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main)
    private var job: Job? = null
    val running: Boolean get() = job?.isActive == true

    fun stop() {
        job?.cancel()
        job = null
        ControlService.instance?.let { it.showPill("Stopped.", Phase.STOPPED); it.hidePillLater() }
    }

    fun start(task: String, cfg: ProviderConfig, listener: Listener, maxTurns: Int = 15) {
        job?.cancel()
        job = scope.launch {
            val (summary, ok) = try { run(task.trim(), cfg, listener, maxTurns) }
                catch (e: kotlinx.coroutines.CancellationException) { "Stopped." to false }
                catch (e: Exception) { (e.message ?: "Something went wrong.") to false }
            ControlService.instance?.let { it.showPill(summary, if (ok) Phase.DONE else Phase.FAILED); it.hidePillLater() }
            listener.finished(summary, ok)
        }
    }

    private suspend fun run(said: String, cfg: ProviderConfig, ui: Listener, maxTurns: Int): Pair<String, Boolean> {
        val ax = ControlService.instance ?: return "Turn on OpenSkydive in Accessibility settings first." to false
        fun say(m: String) { ui.status(m); ax.showPill(m) }

        // A saved routine becomes its steps; anything else is one step.
        val steps = ArrayDeque(Routines.match(said, Routines.load(ax))?.steps ?: listOf(said))
        val opened = ArrayList<String>()
        // Opening an app needs no AI, so those steps run at once.
        while (steps.isNotEmpty()) {
            val name = Routines.appToOpen(steps.first()) ?: break
            say("Opening $name")
            val app = Apps.launch(ax, name) ?: break
            opened += app.label
            steps.removeFirst()
            // Wait for it to show. Opening the next one too early leaves this one on top.
            withTimeoutOrNull(8000) { while (ax.foregroundApp() != app.packageName) delay(100) }
            if (steps.isNotEmpty()) delay(500)
        }
        if (steps.isEmpty()) return "Opened ${opened.joinToString(", ")}." to true
        if (!cfg.ready) return "Add your AI key in OpenSkydive first." to false
        val task = steps.joinToString(", then ")

        val done = ArrayList(opened.map { "Open $it" })
        val feedback = ArrayList<String>()
        var emptyReplies = 0
        say("Working on: $task")
        scope.launch(Dispatchers.IO) { Providers.warmUp(cfg) }
        // Let our own window move out of the way before the first screenshot.
        delay(450)

        for (turn in 1..maxTurns) {
            if (!currentCoroutineContext().isActive) break
            val app = ax.foregroundApp()
            if (Privacy.isPrivate(app, ax.pageAddress())) {
                return PRIVATE to false
            }
            val nodes = ax.nodes()
            // Black out password boxes and anything that shows a secret before the screenshot leaves the phone.
            val masks = nodes.filter { (n, _) -> n.label == "password field" || n.label.contains("[hidden ") }.map { it.second }
            val shot = ax.screenshot(masks)
            // The screen may have changed while it was being read.
            if (Privacy.isPrivate(ax.foregroundApp(), ax.pageAddress())) return PRIVATE to false
            val context = Prompt.turn(task, app, nodes.map { it.first }, done, feedback, turn, maxTurns)
            ui.status(if (turn == 1) "Thinking…" else "Next step…")
            ax.showPill(if (turn == 1) "Thinking…" else "Next step…", Phase.THINKING)
            val reply = withContext(Dispatchers.IO) { Providers.send(cfg, context, shot) }
            val commands = Commands.parseAll(reply)
            if (commands.isEmpty()) {
                if (++emptyReplies >= 2) return "The AI didn't send any steps. Try rewording the task." to false
                feedback += "Your last reply had no valid command lines. Reply with commands only."
                continue
            }
            feedback.clear()
            for (cmd in commands) {
                if (!currentCoroutineContext().isActive) break
                when (cmd) {
                    is PhoneCommand.Done -> return cmd.summary to true
                    is PhoneCommand.Say -> { say(cmd.text); continue }
                    is PhoneCommand.Wait -> { delay(cmd.ms); continue }
                    else -> {}
                }
                if (cmd is PhoneCommand.Tap || cmd is PhoneCommand.LongPress) {
                    val (x, y) = if (cmd is PhoneCommand.Tap) cmd.x to cmd.y else (cmd as PhoneCommand.LongPress).x to cmd.y
                    val label = ax.labelAt(x, y, nodes)
                    if (Safety.isRisky(label) && !Safety.approvedByTask(task, label)) {
                        val ok = withTimeoutOrNull(60_000) { ax.ask("Tap \"${label.take(40)}\"?") } ?: false
                        if (!ok) {
                            feedback += "The user declined tapping \"$label\". Do not try it again."
                            break
                        }
                    }
                }
                say(cmd.label())
                val error = execute(ax, cmd)
                if (error != null) {
                    feedback += "${cmd.label()} failed: $error"
                    break
                }
                done += cmd.label()
                // Big screen changes need a fresh look before the next step.
                if (cmd is PhoneCommand.Open || cmd is PhoneCommand.Back || cmd is PhoneCommand.Home ||
                    cmd is PhoneCommand.Recents || cmd is PhoneCommand.Enter) { delay(900); break }
                delay(if (cmd is PhoneCommand.Type) 250 else 450)
            }
        }
        return "Stopped after $maxTurns steps. Try a shorter task." to false
    }

    /** Returns null on success, otherwise a short reason. */
    private suspend fun execute(ax: ControlService, cmd: PhoneCommand): String? = when (cmd) {
        is PhoneCommand.Tap -> if (ax.tap(cmd.x, cmd.y)) null else "Android rejected the tap."
        is PhoneCommand.LongPress -> if (ax.tap(cmd.x, cmd.y, 650)) null else "Android rejected the long press."
        is PhoneCommand.Swipe -> if (ax.swipe(cmd.x1, cmd.y1, cmd.x2, cmd.y2)) null else "Android rejected the swipe."
        is PhoneCommand.Scroll -> if (ax.scroll(cmd.down)) null else "Android rejected the scroll."
        is PhoneCommand.Type -> ax.type(cmd.text)
        is PhoneCommand.Enter -> if (ax.enter()) null else "No field to press Enter in."
        is PhoneCommand.Open -> if (Apps.launch(ax, cmd.app) != null) null else "No installed app called \"${cmd.app}\"."
        PhoneCommand.Back -> if (ax.back()) null else "Back didn't work."
        PhoneCommand.Home -> if (ax.home()) null else "Home didn't work."
        PhoneCommand.Recents -> if (ax.recents()) null else "Recent apps didn't open."
        else -> null
    }
}
