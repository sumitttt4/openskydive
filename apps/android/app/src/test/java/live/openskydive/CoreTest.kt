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
