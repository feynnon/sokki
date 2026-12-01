// SPDX-License-Identifier: GPL-3.0-only
package dev.verbatim.sokki

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import java.io.File

// The Mac's word judge answers with its rules (sokki_link::WordRules); made-up words.
class WordJudgeTest {
    private fun rules(json: String): File = File.createTempFile("rules", ".json").apply { writeText(json); deleteOnExit() }

    @Test fun readsWordsAndFixes() {
        val (words, fixes) = WordJudge.readRules(rules("""{"words":["Quorbit","Zelvan"],"fixes":[["morgne","morgen"],["Abstimmugn","Abstimmung"]]}"""))
        assertEquals(listOf("Quorbit", "Zelvan"), words)
        assertEquals(mapOf("morgne" to "morgen", "abstimmugn" to "Abstimmung"), fixes)
    }

    @Test fun aFixKeepsTheTypedCapitalAndNeedsARule() {
        WordJudge.useRules(rules("""{"words":[],"fixes":[["morgne","morgen"],["abstimmugn","Abstimmung"]]}"""))
        assertEquals("morgen", WordJudge.fixFor("morgne"))
        assertEquals("Morgen", WordJudge.fixFor("Morgne"))
        assertEquals("Abstimmung", WordJudge.fixFor("abstimmugn"))
        assertNull(WordJudge.fixFor("Quorbit"))
    }

    @Test fun aBrokenFileIsNoRules() {
        val (words, fixes) = WordJudge.readRules(rules("not json"))
        assertEquals(emptyList<String>(), words)
        assertEquals(emptyMap<String, String>(), fixes)
    }
}
