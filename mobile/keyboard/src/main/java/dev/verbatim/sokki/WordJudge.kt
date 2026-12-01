package dev.verbatim.sokki

import android.content.Context
import android.util.Log
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.util.Locale
import java.util.concurrent.Executors

// The word judge on the phone (Robin, 30.11.2026: "Same for autocorrect on the phone, please").
// The keyboard has no language model, so the paired Mac judges (src-tauri word_judge.rs, with
// the language model set there): a word the keyboard didn't know and left as typed waits in
// sokki_judge_queue.jsonl with the text before it. When the keyboard opens and the link to the
// Mac is up, the waiting words go to the Mac (`Words` over sokki-link) and the Mac answers with
// every rule it has: the user's words (never changed, like Typos.learn) and typo fixes (written
// as the fix from then on). Nothing shows while typing. Without a paired Mac nothing leaves the
// phone and the words stay as they are.
object WordJudge {
    private const val TAG = "SokkiWordJudge"
    private const val QUEUE = "sokki_judge_queue.jsonl"
    private const val RULES = "sokki_judge_rules.json"
    private const val MAX_QUEUE = 500
    // the link's header stays under 64 KB: 60 words of 250 characters (sokki_link::WORDS_PER_CALL)
    private const val CONTEXT = 250
    private const val PER_CALL = 60
    // and by bytes (emoji, escaped control characters): the request's header is at most 64 KB
    private const val MAX_BYTES = 56_000
    // Ask the Mac at most this often (the keyboard opens many times a minute).
    private const val EVERY_MS = 60_000L

    private val io = Executors.newSingleThreadExecutor()
    @Volatile private var dir: File? = null
    @Volatile private var fixes: Map<String, String> = emptyMap()
    private val queued = HashSet<String>()
    @Volatile private var lastSync = 0L

    @JvmStatic fun init(context: Context) {
        val d = context.applicationContext.filesDir
        dir = d
        io.execute {
            fixes = readRules(File(d, RULES)).second
            val q = File(d, QUEUE)
            if (q.exists()) synchronized(queued) {
                q.readLines().mapNotNullTo(queued) { runCatching { JSONObject(it).getString("word") }.getOrNull() }
            }
        }
    }

    /** The rule for [typed], if the Mac's judge made one; a capital typed first stays. */
    @JvmStatic fun fixFor(typed: String): String? {
        val fix = fixes[typed.lowercase(Locale.ROOT)] ?: return null
        if (fix == typed) return null
        return if (typed.firstOrNull()?.isUpperCase() == true) fix.replaceFirstChar { it.uppercase(Locale.ROOT) } else fix
    }

    /** The keyboard committed [word] as typed: if its tables don't know it, it waits for the judge. */
    @JvmStatic fun left(word: String, before: CharSequence?) {
        if (word.length < 3 || !word.all { it.isLetter() || it == '-' || it == '\'' }) return
        if (Typos.isKnown(word) || fixes.containsKey(word.lowercase(Locale.ROOT))) return
        val d = dir ?: return
        synchronized(queued) {
            if (queued.size >= MAX_QUEUE || !queued.add(word)) return
        }
        val text = before?.toString().orEmpty()
        val line = text.substring(text.lastIndexOf('\n') + 1).takeLast(CONTEXT)
        val context = if (line.endsWith(word)) line else "$line $word".trim()
        io.execute {
            try {
                File(d, QUEUE).appendText(JSONObject().put("word", word).put("context", context).toString() + "\n")
            } catch (e: Exception) {
                Log.w(TAG, "can't keep a word for the judge", e)
            }
        }
    }

    /** The keyboard opened: send the waiting words to the Mac and take its rules (in the background). */
    @JvmStatic fun sync(send: (String) -> String?) {
        val d = dir ?: return
        val now = android.os.SystemClock.elapsedRealtime()
        if (lastSync != 0L && now - lastSync < EVERY_MS) return
        lastSync = now
        io.execute {
            val q = File(d, QUEUE)
            // only whole lines that fit: the rest waits for the next call
            val lines = ArrayList<String>()
            var bytes = 2
            for (l in if (q.exists()) q.readLines().filter { it.isNotBlank() } else emptyList()) {
                val n = l.toByteArray(Charsets.UTF_8).size + 1
                if (lines.size >= PER_CALL || bytes + n > MAX_BYTES) break
                lines.add(l)
                bytes += n
            }
            val items = JSONArray()
            for (l in lines) runCatching { items.put(JSONObject(l)) }
            val answer = try { send(items.toString()) } catch (e: Throwable) { Log.w(TAG, "word judge: link", e); null }
                ?: return@execute
            try {
                File(d, RULES).writeText(answer)
                val (words, f) = readRules(File(d, RULES))
                fixes = f
                for (w in words) Typos.learn(w)
                // only what was sent; words noted meanwhile stay
                val rest = if (q.exists()) q.readLines().filter { it.isNotBlank() }.drop(lines.size) else emptyList()
                q.writeText(rest.joinToString("") { it + "\n" })
                synchronized(queued) { queued.removeAll(lines.mapNotNull { runCatching { JSONObject(it).getString("word") }.getOrNull() }.toSet()) }
                Log.i(TAG, "word judge: ${lines.size} words sent, ${words.size} words and ${f.size} fixes back")
            } catch (e: Exception) {
                Log.w(TAG, "word judge: bad answer", e)
            }
        }
    }

    /** Takes the typo fixes of a rules file (tests). */
    internal fun useRules(file: File) {
        fixes = readRules(file).second
    }

    /** The Mac's rules file: (words, typed -> fix). */
    internal fun readRules(file: File): Pair<List<String>, Map<String, String>> {
        if (!file.exists()) return emptyList<String>() to emptyMap()
        return try {
            val o = JSONObject(file.readText())
            val words = o.optJSONArray("words") ?: JSONArray()
            val fx = o.optJSONArray("fixes") ?: JSONArray()
            val map = HashMap<String, String>()
            for (i in 0 until fx.length()) {
                val p = fx.optJSONArray(i) ?: continue
                map[p.getString(0).lowercase(Locale.ROOT)] = p.getString(1)
            }
            (0 until words.length()).map { words.getString(it) } to map
        } catch (e: Exception) {
            emptyList<String>() to emptyMap()
        }
    }
}
