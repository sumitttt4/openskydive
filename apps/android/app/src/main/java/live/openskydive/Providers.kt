package live.openskydive

import org.json.JSONArray
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL

enum class Vendor(val title: String, val defaultModel: String, val needsUrl: Boolean = false, val signIn: Boolean = false) {
    CHATGPT("ChatGPT (sign in, Plus or Pro)", "gpt-5", signIn = true),
    GEMINI("Google Gemini", "gemini-2.5-flash"),
    OPENAI("OpenAI", "gpt-4.1-mini"),
    OPENROUTER("OpenRouter", "google/gemini-2.5-flash"),
    ANTHROPIC("Claude", "claude-sonnet-4-5"),
    COMPATIBLE("OpenAI-compatible server", "qwen2.5vl:7b", needsUrl = true),
}

data class ProviderConfig(val vendor: Vendor, val model: String, val apiKey: String, val baseUrl: String = "") {
    val ready: Boolean get() = model.isNotBlank() && (apiKey.isNotBlank() || vendor == Vendor.COMPATIBLE || vendor.signIn) &&
        (!vendor.needsUrl || baseUrl.startsWith("http"))
}

class ProviderException(message: String) : Exception(message)

/** A request ready to send: URL, headers and JSON body. Built without I/O so it can be tested. */
data class PlannedRequest(val url: String, val headers: Map<String, String>, val body: JSONObject)

object Providers {
    fun request(cfg: ProviderConfig, context: String, jpegBase64: String?): PlannedRequest = when (cfg.vendor) {
        Vendor.CHATGPT -> PlannedRequest("${SignIn.API}/responses", emptyMap(), SignIn.planBody(cfg.model.trim(), context, jpegBase64))
        Vendor.GEMINI -> {
            val parts = JSONArray().put(JSONObject().put("text", context))
            if (jpegBase64 != null) parts.put(JSONObject().put("inline_data",
                JSONObject().put("mime_type", "image/jpeg").put("data", jpegBase64)))
            val gen = JSONObject().put("temperature", 0.1).put("maxOutputTokens", 1024)
            // Flash models answer faster without thinking.
            if (cfg.model.contains("flash")) gen.put("thinkingConfig", JSONObject().put("thinkingBudget", 0))
            PlannedRequest(
                "https://generativelanguage.googleapis.com/v1beta/models/${cfg.model.trim()}:generateContent",
                mapOf("x-goog-api-key" to cfg.apiKey.trim()),
                JSONObject()
                    .put("system_instruction", JSONObject().put("parts", JSONArray().put(JSONObject().put("text", Prompt.SYSTEM))))
                    .put("contents", JSONArray().put(JSONObject().put("role", "user").put("parts", parts)))
                    .put("generationConfig", gen),
            )
        }
        Vendor.ANTHROPIC -> {
            val content = JSONArray()
            if (jpegBase64 != null) content.put(JSONObject().put("type", "image").put("source",
                JSONObject().put("type", "base64").put("media_type", "image/jpeg").put("data", jpegBase64)))
            content.put(JSONObject().put("type", "text").put("text", context))
            PlannedRequest(
                "https://api.anthropic.com/v1/messages",
                mapOf("x-api-key" to cfg.apiKey.trim(), "anthropic-version" to "2023-06-01"),
                JSONObject().put("model", cfg.model.trim()).put("max_tokens", 512).put("system", Prompt.SYSTEM)
                    .put("messages", JSONArray().put(JSONObject().put("role", "user").put("content", content))),
            )
        }
        else -> {
            val base = when (cfg.vendor) {
                Vendor.OPENAI -> "https://api.openai.com/v1"
                Vendor.OPENROUTER -> "https://openrouter.ai/api/v1"
                else -> cfg.baseUrl.trim().trimEnd('/').removeSuffix("/chat/completions")
            }
            val content = JSONArray().put(JSONObject().put("type", "text").put("text", context))
            if (jpegBase64 != null) content.put(JSONObject().put("type", "image_url")
                .put("image_url", JSONObject().put("url", "data:image/jpeg;base64,$jpegBase64")))
            val headers = buildMap {
                if (cfg.apiKey.isNotBlank()) put("Authorization", "Bearer ${cfg.apiKey.trim()}")
                if (cfg.vendor == Vendor.OPENROUTER) { put("HTTP-Referer", "https://openskydive.live"); put("X-Title", "OpenSkydive") }
            }
            PlannedRequest(
                "$base/chat/completions",
                headers,
                JSONObject().put("model", cfg.model.trim()).put("temperature", 0.1).put("max_tokens", 512)
                    .put("messages", JSONArray()
                        .put(JSONObject().put("role", "system").put("content", Prompt.SYSTEM))
                        .put(JSONObject().put("role", "user").put("content", content))),
            )
        }
    }

    /** Pulls the reply text out of a provider response. */
    fun replyText(vendor: Vendor, json: JSONObject): String = when (vendor) {
        Vendor.GEMINI -> {
            val parts = json.optJSONArray("candidates")?.optJSONObject(0)?.optJSONObject("content")?.optJSONArray("parts")
            buildString { if (parts != null) for (i in 0 until parts.length()) {
                val p = parts.optJSONObject(i) ?: continue
                if (!p.optBoolean("thought")) append(p.optString("text"))
            } }
        }
        Vendor.ANTHROPIC -> {
            val c = json.optJSONArray("content")
            buildString { if (c != null) for (i in 0 until c.length()) append(c.optJSONObject(i)?.optString("text").orEmpty()) }
        }
        else -> json.optJSONArray("choices")?.optJSONObject(0)?.optJSONObject("message")?.optString("content").orEmpty()
    }

    /** Never shows the key back to the user. */
    fun cleanError(raw: String, key: String): String {
        var s = raw
        if (key.length > 4) s = s.replace(key.trim(), "•••")
        s = s.replace(Regex("(sk|AIza|sk-ant|sk-or)[A-Za-z0-9_\\-]{8,}"), "•••")
        return s.take(300)
    }

    /** Sends one turn and returns the reply text. Blocking: call off the main thread. */
    fun send(cfg: ProviderConfig, context: String, jpegBase64: String?, timeoutMs: Int = 60_000): String {
        if (cfg.vendor == Vendor.CHATGPT) return Accounts.chatGptPlan(cfg.model.trim(), context, jpegBase64)
        val req = request(cfg, context, jpegBase64)
        val conn = URL(req.url).openConnection() as HttpURLConnection
        try {
            conn.requestMethod = "POST"
            conn.connectTimeout = 15_000
            conn.readTimeout = timeoutMs
            conn.doOutput = true
            conn.setRequestProperty("Content-Type", "application/json")
            req.headers.forEach { (k, v) -> conn.setRequestProperty(k, v) }
            conn.outputStream.use { it.write(req.body.toString().toByteArray()) }
            val code = conn.responseCode
            val text = (if (code in 200..299) conn.inputStream else conn.errorStream)?.bufferedReader()?.use { it.readText() }.orEmpty()
            if (code !in 200..299) {
                val hint = when (code) {
                    400 -> "Check the model name and that it accepts images."
                    401, 403 -> "Check your API key."
                    404 -> "Model not found. Check the model name."
                    429 -> "Rate limit or quota reached. Wait a minute or check your plan."
                    else -> "The AI service returned an error."
                }
                throw ProviderException("${cfg.vendor.title} error $code. $hint ${cleanError(text, cfg.apiKey).take(160)}".trim())
            }
            // The body was read to the end, so the connection stays open for the next step.
            return replyText(cfg.vendor, JSONObject(text))
        } catch (e: java.io.IOException) {
            conn.disconnect()
            throw e
        }
    }

    /** Opens the connection while the first screenshot is taken. Sends no key or data; errors are ignored. */
    fun warmUp(cfg: ProviderConfig) {
        try {
            val url = when (cfg.vendor) {
                Vendor.CHATGPT -> SignIn.API + "/models"
                else -> request(cfg, "", null).url
            }
            val conn = URL(url).openConnection() as HttpURLConnection
            conn.requestMethod = "HEAD"
            conn.connectTimeout = 5_000
            conn.readTimeout = 5_000
            conn.responseCode
            (conn.errorStream ?: conn.inputStream)?.close()
        } catch (_: Exception) {}
    }
}
