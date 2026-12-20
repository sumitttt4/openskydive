package live.openskydive

/** One action the AI asks for. Coordinates are on a 0-1000 grid over the screenshot. */
sealed class PhoneCommand {
    data class Tap(val x: Int, val y: Int) : PhoneCommand()
    data class LongPress(val x: Int, val y: Int) : PhoneCommand()
    data class Swipe(val x1: Int, val y1: Int, val x2: Int, val y2: Int) : PhoneCommand()
    data class Type(val text: String) : PhoneCommand()
    data class Open(val app: String) : PhoneCommand()
    data class Scroll(val down: Boolean) : PhoneCommand()
    data class Wait(val ms: Long) : PhoneCommand()
    data class Say(val text: String) : PhoneCommand()
    data class Done(val summary: String) : PhoneCommand()
    object Back : PhoneCommand()
    object Home : PhoneCommand()
    object Recents : PhoneCommand()
    object Enter : PhoneCommand()

    /** True when the command changes something on the phone. */
    val acts: Boolean get() = this !is Wait && this !is Say && this !is Done

    fun label(): String = when (this) {
        is Tap -> "Tap ($x, $y)"
        is LongPress -> "Long press ($x, $y)"
        is Swipe -> "Swipe"
        is Type -> "Type \"${text.take(40)}\""
        is Open -> "Open $app"
        is Scroll -> if (down) "Scroll down" else "Scroll up"
        is Wait -> "Wait"
        is Say -> text
        is Done -> summary
        Back -> "Back"
        Home -> "Home"
        Recents -> "Recent apps"
        Enter -> "Enter"
    }
}

object Commands {
    private val quoted = Regex("^\"(.*)\"$", RegexOption.DOT_MATCHES_ALL)

    private fun text(raw: String): String? {
        val t = raw.trim()
        val m = quoted.find(t)
        val body = m?.groupValues?.get(1) ?: t.takeIf { it.isNotEmpty() } ?: return null
        return body.replace("\\n", "\n").replace("\\\"", "\"")
    }

    private fun grid(s: String): Int? = s.toDoubleOrNull()?.toInt()?.takeIf { it in 0..1000 }

    /** Parses one line. Unknown or malformed lines return null and are skipped. */
    fun parse(line: String): PhoneCommand? {
        val clean = line.trim().removePrefix("-").trim().trimEnd(';')
        if (clean.isEmpty() || clean.startsWith("```")) return null
        val verb = clean.substringBefore(' ').lowercase()
        val rest = clean.substringAfter(' ', "").trim()
        val nums = rest.split(Regex("\\s+")).filter { it.isNotEmpty() }
        return when (verb) {
            "tap", "click" -> {
                val x = nums.getOrNull(0)?.let(::grid); val y = nums.getOrNull(1)?.let(::grid)
                if (x != null && y != null) PhoneCommand.Tap(x, y) else null
            }
            "long", "longpress", "long_press", "hold" -> {
                val x = nums.getOrNull(0)?.let(::grid); val y = nums.getOrNull(1)?.let(::grid)
                if (x != null && y != null) PhoneCommand.LongPress(x, y) else null
            }
            "swipe", "drag" -> {
                val v = nums.take(4).map(::grid)
                if (v.size == 4 && v.all { it != null }) PhoneCommand.Swipe(v[0]!!, v[1]!!, v[2]!!, v[3]!!) else null
            }
            "type" -> text(rest)?.takeIf { it.isNotEmpty() && it.length <= 4000 }?.let { PhoneCommand.Type(it) }
            "open", "launch" -> text(rest)?.takeIf { it.isNotBlank() && it.length <= 80 }?.let { PhoneCommand.Open(it) }
            "scroll" -> when (nums.firstOrNull()?.lowercase()) {
                "up" -> PhoneCommand.Scroll(false)
                "down", null -> PhoneCommand.Scroll(true)
                else -> null
            }
            "wait" -> PhoneCommand.Wait((nums.firstOrNull()?.toLongOrNull() ?: 800).coerceIn(100, 10_000))
            "say" -> text(rest)?.let { PhoneCommand.Say(it) }
            "done" -> PhoneCommand.Done(text(rest) ?: "Done.")
            "back" -> PhoneCommand.Back
            "home" -> PhoneCommand.Home
            "recents" -> PhoneCommand.Recents
            "enter", "submit" -> PhoneCommand.Enter
            "press" -> when (rest.lowercase()) {
                "back" -> PhoneCommand.Back
                "home" -> PhoneCommand.Home
                "enter" -> PhoneCommand.Enter
                "recents" -> PhoneCommand.Recents
                else -> null
            }
            else -> null
        }
    }

    /** Parses a full reply, keeping at most [limit] commands. */
    fun parseAll(reply: String, limit: Int = 6): List<PhoneCommand> =
        reply.lines().mapNotNull(::parse).take(limit)
}
