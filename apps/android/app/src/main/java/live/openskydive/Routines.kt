package live.openskydive

import android.content.Context
import org.json.JSONArray
import org.json.JSONObject

/** A phrase and what to do when it is said: "good morning" -> open Mail, open Calendar. */
data class Routine(val phrase: String, val steps: List<String>)

object Routines {
    const val MAX = 30
    private const val VERBS = "open|launch|start|go to|turn|play|pause|search|find|send|post|type|write|call|text|set|show|check|read|tell|take|tap|close|scroll|reply|message|add|create|make"
    private val startsWithVerb = Regex("^(?:$VERBS)\\b", RegexOption.IGNORE_CASE)
    private val opens = Regex("^(?:open|launch)\\s+(?:the\\s+|my\\s+)?(.{1,40})$", RegexOption.IGNORE_CASE)
    private val teachPunctuated = Regex("^when(?:ever)? i say\\s+[\"“]?([^\"”,:]{2,60}?)[\"”]?\\s*[,:]\\s*(.+)$", setOf(RegexOption.IGNORE_CASE, RegexOption.DOT_MATCHES_ALL))
    private val teachSpoken = Regex("^when(?:ever)? i say\\s+[\"“]?(.{2,60}?)[\"”]?\\s+(?:then\\s+)?((?:$VERBS)\\b.+)$", setOf(RegexOption.IGNORE_CASE, RegexOption.DOT_MATCHES_ALL))
    private val lead = Regex("^(?:(?:hey sky ?dive|please|ok|okay)\\s+)+")

    /** Lower case, no punctuation, no "please": what two ways of saying the same phrase share. */
    fun normalize(raw: String): String = raw.lowercase().replace("'", "").replace("’", "")
        .replace(Regex("[^\\p{L}\\p{N}]+"), " ").trim().replace(lead, "").removeSuffix(" please").trim()

    /** Splits "open Mail then Calendar and post hi" into single steps, leaving "to Bob and Alice" whole. */
    fun steps(raw: String): List<String> {
        val out = ArrayList<String>()
        for (part in raw.split(Regex("\\s*(?:\\n|;|,?\\s+(?:and\\s+)?then\\s+)\\s*", RegexOption.IGNORE_CASE))) {
            // Commas and "and" only separate steps when what follows is clearly its own step.
            for (piece in splitJoined(part.trim().trimEnd('.', ','))) {
                val previous = out.lastOrNull()
                val bareApp = !startsWithVerb.containsMatchIn(piece) && piece.split(' ').size <= 3 &&
                    previous != null && opens.matches(previous)
                if (piece.isNotBlank()) out += if (bareApp) "open $piece" else piece
            }
        }
        return out.map { it.trim().take(300) }.filter { it.isNotEmpty() }.take(12)
    }

    private fun splitJoined(text: String): List<String> {
        val out = ArrayList<String>()
        var current = ""
        val joiners = Regex("\\s*,\\s*(?:and\\s+)?|\\s+and\\s+", RegexOption.IGNORE_CASE)
        var at = 0
        for (m in joiners.findAll(text)) {
            val piece = text.substring(at, m.range.first)
            val before = current + piece
            val after = text.substring(m.range.last + 1)
            val next = after.split(joiners, 2).first()
            // "open Mail, Maps and Calendar": Maps still belongs to the open that started the list.
            val opening = opens.matches(before.trim()) || (out.isNotEmpty() && opens.matches(out[0]) && !startsWithVerb.containsMatchIn(before.trim()))
            val split = startsWithVerb.containsMatchIn(after) || (opening && next.trim().split(' ').size <= 3)
            if (split) { out += before.trim(); current = "" } else current = before + m.value
            at = m.range.last + 1
        }
        out += (current + text.substring(at)).trim()
        return out
    }

    /** "When I say good morning, open Mail then Calendar" becomes a routine. */
    fun teach(raw: String): Routine? {
        val text = raw.trim()
        val m = teachPunctuated.find(text) ?: teachSpoken.find(text) ?: return null
        val phrase = m.groupValues[1].trim()
        val steps = steps(m.groupValues[2].trim().removePrefix("do ").trim())
        return Routine(phrase, steps).takeIf { normalize(phrase).isNotEmpty() && steps.isNotEmpty() }
    }

    fun match(said: String, saved: List<Routine>): Routine? {
        val want = normalize(said)
        return if (want.isEmpty()) null else saved.firstOrNull { normalize(it.phrase) == want }
    }

    /** The app a step opens, when the step is nothing more than that. */
    fun appToOpen(step: String): String? = opens.find(step.trim().trimEnd('.', '!'))?.groupValues?.get(1)?.trim()

    /** The new or changed routine replaces one with the same phrase. */
    fun with(saved: List<Routine>, routine: Routine): List<Routine> =
        (listOf(routine) + saved.filter { normalize(it.phrase) != normalize(routine.phrase) }).take(MAX)

    fun toJson(list: List<Routine>): String = JSONArray().apply {
        list.forEach { put(JSONObject().put("phrase", it.phrase).put("steps", JSONArray(it.steps))) }
    }.toString()

    fun fromJson(raw: String?): List<Routine> = runCatching {
        val a = JSONArray(raw ?: "[]")
        (0 until a.length()).map { i ->
            val o = a.getJSONObject(i); val s = o.getJSONArray("steps")
            Routine(o.getString("phrase"), (0 until s.length()).map(s::getString))
        }
    }.getOrDefault(emptyList())

    fun load(context: Context) = fromJson(Prefs.of(context).getString("routines", null))
    fun save(context: Context, list: List<Routine>) = Prefs.of(context).edit().putString("routines", toJson(list)).apply()
}

/** Everything the app remembers on this phone. */
object Prefs {
    fun of(context: Context) = context.getSharedPreferences("openskydive", Context.MODE_PRIVATE)!!

    fun vendor(context: Context) = Vendor.values().firstOrNull { it.name == of(context).getString("vendor", null) } ?: Vendor.CHATGPT

    fun config(context: Context): ProviderConfig {
        val p = of(context); val v = vendor(context)
        return ProviderConfig(v, p.getString("model", null) ?: v.defaultModel, p.getString("key", "")!!, p.getString("url", "")!!)
    }

    /** True once the chosen AI can answer. */
    fun aiReady(context: Context): Boolean {
        val c = config(context)
        return c.ready && (c.vendor != Vendor.CHATGPT || Accounts.chatGptSignedIn)
    }
}
