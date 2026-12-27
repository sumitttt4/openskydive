package live.openskydive

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class RoutinesTest {
    private val morning = Routine("good morning", listOf("open Mail", "open Calendar"))

    @Test fun teachesFromSpeechAndTyping() {
        assertEquals(morning, Routines.teach("When I say good morning, open Mail then Calendar"))
        assertEquals(morning, Routines.teach("when I say \"good morning\": open Mail and open Calendar."))
        // Speech has no commas.
        assertEquals(morning, Routines.teach("when I say good morning open Mail and Calendar"))
        assertNull(Routines.teach("open Mail when I say so"))
        assertNull(Routines.teach("when I say good morning,"))
    }

    @Test fun splitsOnlyRealSteps() {
        assertEquals(listOf("open Chrome", "post hello on X"), Routines.steps("open Chrome and post hello on X"))
        assertEquals(listOf("send hi to Bob and Alice"), Routines.steps("send hi to Bob and Alice"))
        assertEquals(listOf("open Mail", "open Maps", "open Calendar"), Routines.steps("open Mail, Maps and Calendar"))
        assertEquals(listOf("Open Mail", "read the newest one, slowly"), Routines.steps("Open Mail\n\nread the newest one, slowly\n"))
        assertTrue(Routines.steps("  ,").isEmpty())
    }

    @Test fun matchesThePhraseOnly() {
        val saved = listOf(morning)
        assertEquals(morning, Routines.match("Hey Skydive, good morning!", saved))
        assertEquals(morning, Routines.match("Good morning please", saved))
        assertNull(Routines.match("say good morning to Bob", saved))
        assertNull(Routines.match("", saved))
    }

    @Test fun replacesTheSamePhraseAndSurvivesStorage() {
        val changed = Routine("Good morning!", listOf("open Maps"))
        assertEquals(listOf(changed), Routines.with(listOf(morning), changed))
        assertEquals(listOf(morning), Routines.fromJson(Routines.toJson(listOf(morning))))
        assertTrue(Routines.fromJson("broken").isEmpty())
    }

    @Test fun findsStepsThatOnlyOpenAnApp() {
        assertEquals("Mail", Routines.appToOpen("Open the Mail."))
        assertNull(Routines.appToOpen("find Mail"))
    }

    @Test fun hearsAChosenName() {
        assertEquals("open notes", WakePhrase.after("Hey Jarvis, open notes", "Jarvis"))
        assertEquals("open notes", WakePhrase.after("hey jar vis open notes", "Jarvis"))
        assertEquals("abre notas", WakePhrase.after("Hey José abre notas", "Jose"))
        assertEquals("open notes", WakePhrase.after("Hey Skydive, open notes", "Jarvis"))
        assertEquals("", WakePhrase.after("hey jarvis", "Jarvis"))
        assertNull(WakePhrase.after("hey James open notes", "Jarvis"))
        assertNull(WakePhrase.after("hey Mix open notes", "Max"))
        assertNull(WakePhrase.after("Jarvis open notes", "Jarvis"))
        assertNull(WakePhrase.issue("Jarvis"))
        assertTrue(WakePhrase.issue("Al") != null && WakePhrase.issue("R2D2") != null && WakePhrase.issue("one two three") != null)
    }

    @Test fun hearsTheWakePhrase() {
        assertEquals("open notes", WakePhrase.after("Hey, Skydive! open notes"))
        assertEquals("", WakePhrase.after("hey sky dive"))
        assertNull(WakePhrase.after("she said hey skydive"))
        assertNull(WakePhrase.after("skydive tomorrow"))
        assertTrue(WakePhrase.isStop("Stop."))
    }
}
