package live.openskydive

import org.json.JSONArray
import org.json.JSONObject
import java.math.BigInteger
import java.net.URLDecoder
import java.net.URLEncoder
import java.security.KeyFactory
import java.security.MessageDigest
import java.security.SecureRandom
import java.security.Signature
import java.security.spec.RSAPublicKeySpec
import java.util.Base64

/**
 * Pure pieces of browser sign-in (no Android, no network) so they can be unit tested.
 * Mirrors the Windows app: PKCE, a loopback callback on 127.0.0.1 and a checked ID token.
 */
object SignIn {
    const val AUTH = "https://auth.openai.com"
    const val AUTHORIZE = "$AUTH/api/accounts/authorize"
    const val TOKEN = "$AUTH/api/accounts/oauth/token"
    const val API = "https://api.openai.com/v1"
    const val DIRECT = "chatgpt.tokens.use.direct"
    const val SCOPE = "openid profile email offline_access resource.invoke $DIRECT"
    const val DYNAMIC_CLIENT = "dynamic_agent_client"
    const val OPENROUTER_AUTH = "https://openrouter.ai/auth"
    const val OPENROUTER_KEYS = "https://openrouter.ai/api/v1/auth/keys"

    private val url = Base64.getUrlEncoder().withoutPadding()
    private val rng = SecureRandom()

    fun random(): String = ByteArray(32).also(rng::nextBytes).let(url::encodeToString)

    fun challenge(verifier: String): String =
        url.encodeToString(MessageDigest.getInstance("SHA-256").digest(verifier.toByteArray()))

    private fun enc(v: String) = URLEncoder.encode(v, "UTF-8")

    private fun query(pairs: List<Pair<String, String>>) = pairs.joinToString("&") { (k, v) -> "${enc(k)}=${enc(v)}" }

    fun chatGptUrl(callback: String, state: String, verifier: String, nonce: String, hostId: String, clientId: String?): String {
        val p = mutableListOf(
            "state" to state, "code_challenge" to challenge(verifier), "code_challenge_method" to "S256",
            "response_type" to "code", "redirect_uri" to callback, "scope" to SCOPE, "resource" to API,
            "ext_agent_host_id" to hostId, "nonce" to nonce,
        )
        if (clientId != null) p += "client_id" to clientId
        else { p += "client_id" to DYNAMIC_CLIENT; p += "agent_name_hint" to "OpenSkydive" }
        return "$AUTHORIZE?" + query(p)
    }

    fun openRouterUrl(callback: String, state: String, verifier: String): String =
        "$OPENROUTER_AUTH?" + query(listOf("state" to state, "code_challenge" to challenge(verifier),
            "code_challenge_method" to "S256", "callback_url" to callback, "key_label" to "OpenSkydive Android"))

    fun form(pairs: List<Pair<String, String>>) = query(pairs)

    data class Callback(val code: String, val clientId: String)

    /** Reads the browser's request. Wrong path, host or state is ignored. */
    fun callback(request: String, port: Int, state: String): Callback? {
        val lines = request.split("\r\n", "\n")
        val target = lines.firstOrNull()?.removePrefix("GET ")?.substringBefore(' ') ?: return null
        if (!lines.first().startsWith("GET ") || !target.startsWith("/auth/callback?")) return null
        if (lines.none { it.equals("Host: 127.0.0.1:$port", ignoreCase = true) }) return null
        val fields = target.substringAfter('?').split('&').mapNotNull {
            val k = it.substringBefore('=', ""); if (k.isEmpty()) null
            else URLDecoder.decode(k, "UTF-8") to URLDecoder.decode(it.substringAfter('='), "UTF-8")
        }.toMap()
        if (fields["state"] != state) return null
        return Callback(fields["code"].orEmpty(), fields["client_id"].orEmpty())
    }

    fun permitted(scope: String) = scope.split(' ').any { it == DIRECT }

    // ---- ID token -------------------------------------------------------

    private val dec = Base64.getUrlDecoder()
    private fun part(token: String, i: Int) = JSONObject(String(dec.decode(token.split('.')[i])))

    fun header(token: String) = part(token, 0)
    fun claims(token: String) = part(token, 1)

    /** Checks issuer, audience, expiry and nonce. Returns the account subject. */
    fun checkClaims(claims: JSONObject, clientId: String, nonce: String, nowSec: Long): String {
        require(claims.optString("iss") == AUTH) { "Unexpected sign-in issuer" }
        val aud = claims.opt("aud")
        val audOk = when (aud) { is String -> aud == clientId; is JSONArray -> (0 until aud.length()).any { aud.optString(it) == clientId }; else -> false }
        require(audOk) { "Sign-in was for another app" }
        require(claims.optLong("exp") + 30 > nowSec) { "Sign-in expired. Try again." }
        require(claims.optString("nonce") == nonce) { "Sign-in check failed. Try again." }
        return claims.optString("sub").takeIf { it.isNotEmpty() } ?: error("Missing account")
    }

    /** RS256 signature check against OpenAI's published keys. */
    fun verifySignature(token: String, jwks: JSONObject): Boolean {
        val h = header(token)
        if (h.optString("alg") != "RS256") return false
        val kid = h.optString("kid")
        val keys = jwks.optJSONArray("keys") ?: return false
        val jwk = (0 until keys.length()).map { keys.getJSONObject(it) }.firstOrNull { it.optString("kid") == kid } ?: return false
        val n = BigInteger(1, dec.decode(jwk.getString("n")))
        val e = BigInteger(1, dec.decode(jwk.getString("e")))
        val key = KeyFactory.getInstance("RSA").generatePublic(RSAPublicKeySpec(n, e))
        val pieces = token.split('.')
        return Signature.getInstance("SHA256withRSA").run {
            initVerify(key); update("${pieces[0]}.${pieces[1]}".toByteArray()); verify(dec.decode(pieces[2]))
        }
    }

    // ---- ChatGPT plan replies --------------------------------------------

    /** Collects the streamed text of a Responses reply. */
    fun parseStream(body: String): String {
        val text = StringBuilder()
        for (line in body.lineSequence()) {
            val raw = line.removePrefix("data:").takeIf { line.startsWith("data:") }?.trim() ?: continue
            if (raw == "[DONE]") break
            val ev = try { JSONObject(raw) } catch (_: Exception) { continue }
            when (ev.optString("type")) {
                "response.output_text.delta" -> text.append(ev.optString("delta"))
                "response.completed" -> { require(text.isNotBlank()) { "ChatGPT returned no steps." }; return text.toString() }
                "response.failed", "response.incomplete", "error" -> {
                    if ("subscription_sharing_usage_" in raw) throw ProviderException("ChatGPT plan usage is used up. Check usage at chatgpt.com.")
                    throw ProviderException("ChatGPT didn't finish this request. Check the model accepts images.")
                }
            }
        }
        throw ProviderException("ChatGPT reply was cut off. Nothing was done.")
    }

    fun planBody(model: String, context: String, jpeg: String?): JSONObject {
        val content = JSONArray().put(JSONObject().put("type", "input_text").put("text", context))
        if (jpeg != null) content.put(JSONObject().put("type", "input_image").put("image_url", "data:image/jpeg;base64,$jpeg"))
        return JSONObject().put("model", model).put("instructions", Prompt.SYSTEM).put("store", false).put("stream", true)
            .put("input", JSONArray().put(JSONObject().put("role", "user").put("content", content)))
    }

    /** Models the ChatGPT plan lists that accept screenshots. */
    fun planModels(json: JSONObject): List<Pair<String, String>> {
        val items = json.optJSONArray("models") ?: return emptyList()
        return (0 until minOf(items.length(), 500)).mapNotNull { i ->
            val m = items.optJSONObject(i) ?: return@mapNotNull null
            if (m.optString("visibility") != "list") return@mapNotNull null
            val id = m.optString("slug").trim().takeIf { it.isNotEmpty() && it.length <= 256 } ?: return@mapNotNull null
            val inputs = m.optJSONArray("input_modalities")
            if (inputs != null && (0 until inputs.length()).none { inputs.optString(it) == "image" }) return@mapNotNull null
            id to m.optString("display_name", id)
        }
    }
}
