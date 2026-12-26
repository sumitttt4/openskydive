package live.openskydive

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.InetAddress
import java.net.ServerSocket
import java.net.SocketTimeoutException
import java.net.URL
import java.security.KeyStore
import java.util.Base64
import java.util.UUID
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/** Encrypts sign-in tokens with a key that never leaves the phone's keystore. */
private object Vault {
    private const val ALIAS = "openskydive.accounts"
    private fun key(): SecretKey {
        val ks = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        (ks.getKey(ALIAS, null) as? SecretKey)?.let { return it }
        return KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore").apply {
            init(KeyGenParameterSpec.Builder(ALIAS, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256).build())
        }.generateKey()
    }
    fun seal(plain: String): String {
        val c = Cipher.getInstance("AES/GCM/NoPadding").apply { init(Cipher.ENCRYPT_MODE, key()) }
        val b = Base64.getEncoder()
        return b.encodeToString(c.iv) + ":" + b.encodeToString(c.doFinal(plain.toByteArray()))
    }
    fun open(sealed: String): String? = try {
        val (iv, data) = sealed.split(':').map { Base64.getDecoder().decode(it) }
        val c = Cipher.getInstance("AES/GCM/NoPadding").apply { init(Cipher.DECRYPT_MODE, key(), GCMParameterSpec(128, iv)) }
        String(c.doFinal(data))
    } catch (_: Exception) { null }
}

/** ChatGPT and OpenRouter sign-in through the phone's browser. */
object Accounts {
    private const val PREFS = "openskydive.accounts"
    private lateinit var app: Context
    private var listener: ServerSocket? = null

    fun init(context: Context) { app = context.applicationContext }

    private fun prefs() = app.getSharedPreferences(PREFS, Context.MODE_PRIVATE)

    private fun load(): JSONObject? = prefs().getString("chatgpt", null)?.let(Vault::open)?.let(::JSONObject)
    private fun save(s: JSONObject) = prefs().edit().putString("chatgpt", Vault.seal(s.toString())).apply()

    val chatGptSignedIn: Boolean get() = ::app.isInitialized && load()?.let { SignIn.permitted(it.optString("scope")) } == true

    fun signOut() = prefs().edit().remove("chatgpt").apply()

    private fun hostId(): String {
        val p = prefs()
        val id = p.getString("host", null) ?: UUID.randomUUID().toString().also { p.edit().putString("host", it).apply() }
        return "urn:uuid:$id"
    }

    fun cancel() { try { listener?.close() } catch (_: Exception) {} }

    private fun http(url: String, method: String = "GET", body: String? = null, type: String = "application/json",
                     headers: Map<String, String> = emptyMap(), timeout: Int = 20_000): Pair<Int, String> {
        val c = URL(url).openConnection() as HttpURLConnection
        try {
            c.instanceFollowRedirects = false
            c.connectTimeout = 15_000; c.readTimeout = timeout; c.requestMethod = method
            headers.forEach { (k, v) -> c.setRequestProperty(k, v) }
            if (body != null) { c.doOutput = true; c.setRequestProperty("Content-Type", type); c.outputStream.use { it.write(body.toByteArray()) } }
            val code = c.responseCode
            val text = (if (code in 200..299) c.inputStream else c.errorStream)?.bufferedReader()?.use { it.readText() }.orEmpty()
            // Read to the end, so the connection can be reused for the next step.
            return code to text
        } catch (e: java.io.IOException) { c.disconnect(); throw e }
    }

    /** Waits on 127.0.0.1 for the browser to come back with the code. */
    private fun receive(server: ServerSocket, state: String): SignIn.Callback {
        val port = server.localPort
        while (true) {
            val socket = server.accept()
            socket.use { s ->
                s.soTimeout = 3000
                val raw = try {
                    val buf = StringBuilder(); val input = s.getInputStream().bufferedReader()
                    while (buf.length < 16_384) { val line = input.readLine() ?: break; buf.append(line).append("\r\n"); if (line.isEmpty()) break }
                    buf.toString()
                } catch (_: SocketTimeoutException) { "" }
                val result = SignIn.callback(raw, port, state)
                val reply = if (result != null)
                    "HTTP/1.1 302 Found\r\nLocation: openskydive://signed-in\r\nContent-Type: text/plain\r\nCache-Control: no-store\r\nConnection: close\r\n\r\nSigned in. Return to OpenSkydive."
                else "HTTP/1.1 400 Bad Request\r\nContent-Type: text/plain\r\nConnection: close\r\n\r\nInvalid sign-in callback. Return to OpenSkydive."
                try { s.getOutputStream().write(reply.toByteArray()) } catch (_: Exception) {}
                if (result != null) return result
            }
        }
    }

    /**
     * Opens the browser, waits up to 3 minutes for the callback, and stores the result.
     * For OpenRouter it returns the new API key; for ChatGPT it returns "".
     */
    suspend fun signIn(context: Context, provider: Vendor): String = withContext(Dispatchers.IO) {
        require(provider == Vendor.CHATGPT || provider == Vendor.OPENROUTER) { "Unsupported sign-in" }
        cancel()
        val server = ServerSocket(0, 4, InetAddress.getByName("127.0.0.1"))
        listener = server
        try {
            val callback = "http://127.0.0.1:${server.localPort}/auth/callback"
            val state = SignIn.random(); val nonce = SignIn.random(); val verifier = SignIn.random()
            val old = if (provider == Vendor.CHATGPT) load() else null
            val url = if (provider == Vendor.CHATGPT)
                SignIn.chatGptUrl(callback, state, verifier, nonce, hostId(), old?.optString("client_id")?.takeIf { it.isNotEmpty() })
            else SignIn.openRouterUrl(callback, state, verifier)
            withContext(Dispatchers.Main) {
                context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
            }
            server.soTimeout = 180_000
            val cb = try { receive(server, state) } catch (_: SocketTimeoutException) { error("Sign-in timed out. Try again.") }
                catch (_: java.net.SocketException) { error("Sign-in cancelled.") }
            require(cb.code.isNotEmpty()) { "Sign-in cancelled." }
            if (provider == Vendor.OPENROUTER) {
                val body = JSONObject().put("code", cb.code).put("code_verifier", verifier).put("code_challenge_method", "S256")
                val (code, text) = http(SignIn.OPENROUTER_KEYS, "POST", body.toString())
                require(code in 200..299) { "OpenRouter sign-in failed ($code)." }
                return@withContext JSONObject(text).optString("key").takeIf { it.isNotEmpty() } ?: error("OpenRouter sent no key.")
            }
            val clientId = old?.optString("client_id")?.takeIf { it.isNotEmpty() }?.also {
                require(cb.clientId.isEmpty() || cb.clientId == it) { "Unexpected app registration. Try again." }
            } ?: cb.clientId.also { require(it.isNotEmpty() && it != SignIn.DYNAMIC_CLIENT) { "Sign-in didn't finish registering. Try again." } }
            val (code, text) = http(SignIn.TOKEN, "POST", SignIn.form(listOf(
                "grant_type" to "authorization_code", "client_id" to clientId, "code" to cb.code,
                "code_verifier" to verifier, "redirect_uri" to callback, "resource" to SignIn.API)),
                type = "application/x-www-form-urlencoded")
            require(code in 200..299) { "ChatGPT sign-in was declined or expired. Try again." }
            val t = JSONObject(text)
            val idToken = t.optString("id_token").takeIf { it.isNotEmpty() } ?: error("ChatGPT sent no identity token.")
            val (jc, jwks) = http("${SignIn.AUTH}/.well-known/jwks.json")
            require(jc == 200 && SignIn.verifySignature(idToken, JSONObject(jwks))) { "Couldn't verify the ChatGPT sign-in." }
            val subject = SignIn.checkClaims(SignIn.claims(idToken), clientId, nonce, System.currentTimeMillis() / 1000)
            if (old != null && old.optString("subject").isNotEmpty())
                require(old.optString("subject") == subject) { "Sign in with the same ChatGPT account, or sign out first." }
            val scope = t.optString("scope")
            save(JSONObject().put("client_id", clientId).put("subject", subject).put("access", t.getString("access_token"))
                .put("refresh", t.optString("refresh_token")).put("scope", scope)
                .put("expires", System.currentTimeMillis() / 1000 + t.optLong("expires_in", 3600)))
            require(SignIn.permitted(scope)) { "Allow ChatGPT plan usage on the sign-in page, then try again." }
            ""
        } finally {
            try { server.close() } catch (_: Exception) {}
            if (listener === server) listener = null
        }
    }

    /** A fresh ChatGPT access token, refreshed when it is about to expire. Blocking. */
    @Synchronized
    fun chatGptToken(): String {
        val s = load() ?: throw ProviderException("Sign in with ChatGPT first.")
        if (!SignIn.permitted(s.optString("scope"))) throw ProviderException("Allow ChatGPT plan usage: sign in again.")
        if (s.optLong("expires") > System.currentTimeMillis() / 1000 + 90) return s.getString("access")
        val refresh = s.optString("refresh").takeIf { it.isNotEmpty() } ?: throw ProviderException("Sign in with ChatGPT again.")
        val (code, text) = http(SignIn.TOKEN, "POST", SignIn.form(listOf("grant_type" to "refresh_token",
            "client_id" to s.getString("client_id"), "resource" to SignIn.API, "refresh_token" to refresh)),
            type = "application/x-www-form-urlencoded")
        if (code !in 200..299) throw ProviderException("ChatGPT sign-in expired. Sign in again.")
        val t = JSONObject(text)
        s.put("access", t.getString("access_token"))
        t.optString("refresh_token").takeIf { it.isNotEmpty() }?.let { s.put("refresh", it) }
        t.optString("scope").takeIf { it.isNotEmpty() }?.let { s.put("scope", it) }
        s.put("expires", System.currentTimeMillis() / 1000 + t.optLong("expires_in", 3600))
        save(s)
        return s.getString("access")
    }

    /** Sends one turn to the ChatGPT plan. Blocking. */
    fun chatGptPlan(model: String, context: String, jpeg: String?): String {
        val (code, text) = http("${SignIn.API}/responses", "POST", SignIn.planBody(model, context, jpeg).toString(),
            headers = mapOf("Authorization" to "Bearer ${chatGptToken()}"), timeout = 90_000)
        when (code) {
            in 200..299 -> {}
            401, 403 -> throw ProviderException("Sign in with ChatGPT again and allow plan usage.")
            402, 429 -> throw ProviderException("ChatGPT plan usage unavailable. Check usage at chatgpt.com.")
            else -> throw ProviderException("ChatGPT request failed ($code). Check the model accepts screenshots.")
        }
        return SignIn.parseStream(text)
    }

    /** Models your ChatGPT plan can use with screenshots. Blocking. */
    fun chatGptModels(): List<Pair<String, String>> {
        val (code, text) = http("${SignIn.API}/models", headers = mapOf("Authorization" to "Bearer ${chatGptToken()}"))
        if (code !in 200..299) throw ProviderException("Couldn't list ChatGPT models ($code).")
        return SignIn.planModels(JSONObject(text))
    }
}
