package live.openskydive

import android.content.Context
import android.content.Intent

object Apps {
    data class Launched(val label: String, val packageName: String)

    private val aliases = mapOf(
        "x" to listOf("x", "twitter"), "twitter" to listOf("x", "twitter"),
        "chrome" to listOf("chrome", "google chrome"), "maps" to listOf("maps", "google maps"),
        "mail" to listOf("gmail", "mail", "email"), "email" to listOf("gmail", "email", "mail"),
        "camera" to listOf("camera"), "settings" to listOf("settings"),
        "play store" to listOf("play store", "google play store"),
        "whatsapp" to listOf("whatsapp"), "youtube" to listOf("youtube"),
    )

    /** Picks the best launcher label for a spoken name: exact, then starts-with, then contains. */
    fun best(name: String, labels: List<String>): String? {
        val want = name.trim().lowercase().removePrefix("the ").removeSuffix(" app").trim()
        if (want.isEmpty()) return null
        val bare = want.removePrefix("google ").removePrefix("microsoft ").trim()
        val names = (aliases[want] ?: aliases[bare] ?: listOf(want, bare)).distinct()
        val lower = labels.associateBy { it.lowercase() }
        for (n in names) lower[n]?.let { return it }
        for (n in names) labels.firstOrNull { it.lowercase().startsWith(n) }?.let { return it }
        if (want.length >= 3) labels.firstOrNull { it.lowercase().contains(want) }?.let { return it }
        return null
    }

    /** Launches an installed app by name. Returns what opened, or null when none matches. */
    fun launch(context: Context, name: String): Launched? {
        val pm = context.packageManager
        val main = Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER)
        val acts = pm.queryIntentActivities(main, 0)
        val byLabel = acts.associateBy { it.loadLabel(pm).toString() }
        val label = best(name, byLabel.keys.toList()) ?: return null
        val info = byLabel.getValue(label).activityInfo
        val intent = Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER)
            .setClassName(info.packageName, info.name)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_RESET_TASK_IF_NEEDED)
        context.startActivity(intent)
        return Launched(label, info.packageName)
    }
}
