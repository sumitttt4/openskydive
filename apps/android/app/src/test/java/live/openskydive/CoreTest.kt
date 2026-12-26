package live.openskydive

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class CommandsTest {
    @Test fun parsesEveryVerb() {
        assertEquals(PhoneCommand.Tap(500, 120), Commands.parse("tap 500 120"))
        assertEquals(PhoneCommand.LongPress(10, 20), Commands.parse("long 10 20"))
        assertEquals(PhoneCommand.Swipe(500, 800, 500, 200), Commands.parse("swipe 500 800 500 200"))
        assertEquals(PhoneCommand.Type("hello \"world\"\nbye"), Commands.parse("type \"hello \\\"world\\\"\\nbye\""))
        assertEquals(PhoneCommand.Open("X"), Commands.parse("open \"X\""))
        assertEquals(PhoneCommand.Scroll(false), Commands.parse("scroll up"))
        assertEquals(PhoneCommand.Scroll(true), Commands.parse("scroll"))
        assertEquals(PhoneCommand.Back, Commands.parse("back"))
        assertEquals(PhoneCommand.Home, Commands.parse("press home"))
        assertEquals(PhoneCommand.Enter, Commands.parse("enter"))
        assertEquals(PhoneCommand.Wait(10_000), Commands.parse("wait 99999"))
        assertEquals(PhoneCommand.Done("Posted it"), Commands.parse("done \"Posted it\""))
    }

    @Test fun skipsJunkAndOutOfRangePoints() {
        assertNull(Commands.parse("tap 1200 50"))
        assertNull(Commands.parse("tap -1 50"))
        assertNull(Commands.parse("Sure! Here is the plan:"))
        assertNull(Commands.parse("```"))
        assertNull(Commands.parse("open \"\""))
        val all = Commands.parseAll("```\ntap 1 2\nI will now\nback\ndone \"ok\"\n```")
        assertEquals(listOf(PhoneCommand.Tap(1, 2), PhoneCommand.Back, PhoneCommand.Done("ok")), all)
    }

    @Test fun capsCommandsPerTurn() {
        assertEquals(6, Commands.parseAll((1..10).joinToString("\n") { "tap $it $it" }).size)
    }
}

class SafetyTest {
    @Test fun finalButtonsNeedApproval() {
        assertTrue(Safety.isRisky("Post"))
        assertTrue(Safety.isRisky("Send message"))
        assertTrue(Safety.isRisky("Pay now"))
        assertFalse(Safety.isRisky("Search"))
        assertFalse(Safety.isRisky("Postcode"))
    }

    @Test fun askingForItCountsAsApproval() {
        assertTrue(Safety.approvedByTask("open X and post hello", "Post"))
        assertTrue(Safety.approvedByTask("tweet good morning", "Post"))
        assertTrue(Safety.approvedByTask("send mom I'm late on WhatsApp", "Send"))
        assertFalse(Safety.approvedByTask("open X and write hello", "Post"))
        assertFalse(Safety.approvedByTask("post this photo", "Delete"))
    }
}

class AppsTest {
    private val labels = listOf("Chrome", "X", "Gmail", "Google Maps", "WhatsApp", "Settings", "Calculator")

    @Test fun findsAppsBySpokenName() {
        assertEquals("X", Apps.best("twitter", labels))
        assertEquals("X", Apps.best("X", labels))
        assertEquals("Chrome", Apps.best("google chrome", labels))
        assertEquals("Gmail", Apps.best("email", labels))
        assertEquals("Google Maps", Apps.best("maps", labels))
        assertEquals("Calculator", Apps.best("the calc app", labels))
        assertNull(Apps.best("telegram", labels))
        assertNull(Apps.best("", labels))
    }
}

class ProvidersTest {
    @Test fun buildsGeminiRequestWithScreenshot() {
        val r = Providers.request(ProviderConfig(Vendor.GEMINI, "gemini-2.5-flash", " key "), "ctx", "IMG")
        assertTrue(r.url.endsWith("/models/gemini-2.5-flash:generateContent"))
        assertEquals("key", r.headers["x-goog-api-key"])
        val parts = r.body.getJSONArray("contents").getJSONObject(0).getJSONArray("parts")
        assertEquals("ctx", parts.getJSONObject(0).getString("text"))
        assertEquals("IMG", parts.getJSONObject(1).getJSONObject("inline_data").getString("data"))
        assertEquals(0, r.body.getJSONObject("generationConfig").getJSONObject("thinkingConfig").getInt("thinkingBudget"))
    }

    @Test fun buildsCompatibleRequests() {
        val r = Providers.request(ProviderConfig(Vendor.COMPATIBLE, "qwen", "", "http://pc:11434/v1/chat/completions/"), "ctx", null)
        assertEquals("http://pc:11434/v1/chat/completions", r.url)
        assertFalse(r.headers.containsKey("Authorization"))
        val or = Providers.request(ProviderConfig(Vendor.OPENROUTER, "m", "k"), "ctx", "IMG")
        assertEquals("https://openrouter.ai/api/v1/chat/completions", or.url)
        assertEquals("Bearer k", or.headers["Authorization"])
    }

    @Test fun readsReplies() {
        val gemini = org.json.JSONObject("""{"candidates":[{"content":{"parts":[{"text":"x","thought":true},{"text":"tap 1 2"}]}}]}""")
        assertEquals("tap 1 2", Providers.replyText(Vendor.GEMINI, gemini))
        val openai = org.json.JSONObject("""{"choices":[{"message":{"content":"back"}}]}""")
        assertEquals("back", Providers.replyText(Vendor.OPENAI, openai))
        val claude = org.json.JSONObject("""{"content":[{"type":"text","text":"home"}]}""")
        assertEquals("home", Providers.replyText(Vendor.ANTHROPIC, claude))
    }

    @Test fun hidesKeysInErrors() {
        val msg = Providers.cleanError("bad key AIzaSyABCDEFGHIJKLMNOP and mysecret123", "mysecret123")
        assertFalse(msg.contains("AIzaSy"))
        assertFalse(msg.contains("mysecret123"))
    }

    @Test fun readinessNeedsKeyOrServer() {
        assertFalse(ProviderConfig(Vendor.GEMINI, "m", "").ready)
        assertTrue(ProviderConfig(Vendor.GEMINI, "m", "k").ready)
        assertFalse(ProviderConfig(Vendor.COMPATIBLE, "m", "", "").ready)
        assertTrue(ProviderConfig(Vendor.COMPATIBLE, "m", "", "http://pc:1234/v1").ready)
    }
}

class PromptTest {
    @Test fun listsControlsForTheAi() {
        val text = Prompt.turn("post hi", "com.twitter.android",
            listOf(UiNode("New post", "Button", 900, 880, clickable = true, editable = false),
                UiNode("What's \"happening\"?", "Field", 500, 200, clickable = true, editable = true, focused = true)),
            listOf("Open X"), emptyList(), 2, 15)
        assertTrue(text.contains("Task: post hi"))
        assertTrue(text.contains("- Button \"New post\" at 900 880 [tap]"))
        assertTrue(text.contains("- Field \"What's 'happening'?\" at 500 200 [field,focused]"))
        assertTrue(text.contains("Done so far: Open X"))
        assertTrue(text.contains("Turn 2 of 15"))
    }
}

class SignInTest {
    @Test fun pkceChallengeMatchesTheStandardExample() {
        // Expected value computed separately: base64url(sha256(verifier)) without padding.
        assertEquals("-RhBNxPf0F6hKw3T0UBrlgwaJ3mV_FfnEp93nA2XIIo", SignIn.challenge("dBjftJeZ4CVP-mJ92K9qnyFzBz8YsDF6a6Z3aU4GvrM"))
        assertFalse(SignIn.random().contains("="))
    }

    @Test fun buildsTheChatGptSignInPage() {
        val url = SignIn.chatGptUrl("http://127.0.0.1:4567/auth/callback", "st", "ver", "no", "urn:uuid:1", null)
        assertTrue(url.startsWith("https://auth.openai.com/api/accounts/authorize?"))
        assertTrue(url.contains("client_id=dynamic_agent_client"))
        assertTrue(url.contains("redirect_uri=http%3A%2F%2F127.0.0.1%3A4567%2Fauth%2Fcallback"))
        assertTrue(url.contains("chatgpt.tokens.use.direct"))
        assertTrue(url.contains("code_challenge_method=S256"))
        val again = SignIn.chatGptUrl("cb", "st", "ver", "no", "h", "client-123")
        assertTrue(again.contains("client_id=client-123"))
        assertFalse(again.contains("dynamic_agent_client"))
    }

    @Test fun acceptsOnlyTheMatchingCallback() {
        val good = "GET /auth/callback?state=xyz&code=abc&client_id=app%201 HTTP/1.1\r\nHost: 127.0.0.1:4567\r\n\r\n"
        assertEquals(SignIn.Callback("abc", "app 1"), SignIn.callback(good, 4567, "xyz"))
        assertNull(SignIn.callback(good, 4567, "other"))
        assertNull(SignIn.callback(good, 9999, "xyz"))
        assertNull(SignIn.callback(good.replace("/auth/callback", "/evil"), 4567, "xyz"))
        assertNull(SignIn.callback("POST /auth/callback?state=xyz HTTP/1.1\r\nHost: 127.0.0.1:4567\r\n", 4567, "xyz"))
    }

    @Test fun checksTokenClaims() {
        val c = org.json.JSONObject("""{"iss":"https://auth.openai.com","aud":["app"],"exp":2000,"nonce":"n","sub":"user-1"}""")
        assertEquals("user-1", SignIn.checkClaims(c, "app", "n", 1000))
        for ((claims, client, nonce, now) in listOf(
            listOf(c, "other", "n", 1000L), listOf(c, "app", "wrong", 1000L), listOf(c, "app", "n", 5000L))) {
            try { SignIn.checkClaims(claims as org.json.JSONObject, client as String, nonce as String, now as Long); org.junit.Assert.fail() }
            catch (_: IllegalArgumentException) {}
        }
    }

    @Test fun verifiesRs256Signatures() {
        val kp = java.security.KeyPairGenerator.getInstance("RSA").apply { initialize(2048) }.generateKeyPair()
        val pub = kp.public as java.security.interfaces.RSAPublicKey
        val b64 = java.util.Base64.getUrlEncoder().withoutPadding()
        fun unsigned(n: java.math.BigInteger) = n.toByteArray().let { if (it[0] == 0.toByte()) it.copyOfRange(1, it.size) else it }
        val head = b64.encodeToString("""{"alg":"RS256","kid":"k1"}""".toByteArray())
        val body = b64.encodeToString("""{"sub":"u"}""".toByteArray())
        val sig = java.security.Signature.getInstance("SHA256withRSA").run { initSign(kp.private); update("$head.$body".toByteArray()); sign() }
        val token = "$head.$body.${b64.encodeToString(sig)}"
        val jwks = org.json.JSONObject().put("keys", org.json.JSONArray().put(org.json.JSONObject()
            .put("kid", "k1").put("n", b64.encodeToString(unsigned(pub.modulus))).put("e", b64.encodeToString(unsigned(pub.publicExponent)))))
        assertTrue(SignIn.verifySignature(token, jwks))
        assertFalse(SignIn.verifySignature("$head.${b64.encodeToString("""{"sub":"admin"}""".toByteArray())}.${b64.encodeToString(sig)}", jwks))
        assertFalse(SignIn.verifySignature(token, org.json.JSONObject().put("keys", org.json.JSONArray())))
    }

    @Test fun readsStreamedPlanReplies() {
        val ok = "data: {\"type\":\"response.output_text.delta\",\"delta\":\"tap 1 2\\n\"}\n" +
            "data: {\"type\":\"response.output_text.delta\",\"delta\":\"done \\\"ok\\\"\"}\n" +
            "data: {\"type\":\"response.completed\"}\n"
        assertEquals("tap 1 2\ndone \"ok\"", SignIn.parseStream(ok))
        try { SignIn.parseStream("data: {\"type\":\"response.output_text.delta\",\"delta\":\"tap\"}\n"); org.junit.Assert.fail() }
        catch (_: ProviderException) {}
        try { SignIn.parseStream("data: {\"type\":\"error\",\"code\":\"subscription_sharing_usage_exceeded\"}\n"); org.junit.Assert.fail() }
        catch (e: ProviderException) { assertTrue(e.message!!.contains("usage")) }
    }

    @Test fun listsOnlyVisibleImageModels() {
        val json = org.json.JSONObject("""{"models":[
            {"slug":"gpt-5","display_name":"GPT-5","visibility":"list","input_modalities":["text","image"]},
            {"slug":"hidden","visibility":"hide"},
            {"slug":"text-only","visibility":"list","input_modalities":["text"]}]}""")
        assertEquals(listOf("gpt-5" to "GPT-5"), SignIn.planModels(json))
    }
}

class PrivacyTest {
    @Test fun masksKeysTokensAndCards() {
        assertEquals("key: [hidden secret]", Privacy.redact("key: sk-proj-" + "a".repeat(24)))
        assertEquals("token [hidden secret]", Privacy.redact("token ghp_abcdefghijklmnopqrstuvwxyz12"))
        assertEquals("card [hidden card] exp", Privacy.redact("card 4111 1111 1111 1111 exp"))
        assertEquals("SSN [hidden secret]", Privacy.redact("SSN 123-45-6789"))
        assertTrue(Privacy.holdsSecret("eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.abcdefghijklmnop"))
    }

    @Test fun leavesOrdinaryTextAlone() {
        for (t in listOf("task-management-overview", "Order 1234567890123 shipped", "Call +1 415 555 0100",
            "Inbox (12) - Gmail", "Total 4,250.00 INR")) assertEquals(t, Privacy.redact(t))
    }

    @Test fun spotsPrivateScreens() {
        assertTrue(Privacy.isPrivate("com.x8bit.bitwarden"))
        assertTrue(Privacy.isPrivate("com.phonepe.app"))
        assertTrue(Privacy.isPrivate("com.someone.mybank"))
        assertTrue(Privacy.isPrivate("com.android.chrome", "www.paypal.com/signin"))
        assertTrue(Privacy.isPrivate("com.android.chrome", "netbanking.hdfcbank.com"))
        assertFalse(Privacy.isPrivate("com.android.chrome", "youtube.com"))
        assertFalse(Privacy.isPrivate("com.android.chrome"))
        assertFalse(Privacy.isPrivate("com.whatsapp"))
    }
}
