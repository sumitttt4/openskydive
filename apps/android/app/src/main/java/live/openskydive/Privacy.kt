package live.openskydive

/**
 * Local privacy shield: masks secrets in screen text before it leaves the phone, and spots
 * password managers, banks and payment screens so they are never shared.
 * Patterns adapted from Benson (MIT, Copyright (c) 2026 Kenvero).
 */
object Privacy {
    private val secret = Regex(listOf(
        "(?s)-----BEGIN [A-Z0-9 ]*PRIVATE KEY(?: BLOCK)?-----.*?(?:-----END [A-Z0-9 ]*PRIVATE KEY(?: BLOCK)?-----|$)",
        "(?i:postgres|postgresql|mysql|mongodb(?:\\+srv)?|redis|rediss|amqps?|https?|ftps?|sftp|ssh|wss?)://[^:\\s/@]+:[^@\\s/]+@",
        "sk-(?:ant-|proj-|live-|test-|or-v1-)[A-Za-z0-9_\\-]{16,}",
        "(?<![A-Za-z0-9])sk-[A-Za-z0-9_\\-]{16,}",
        "(?:sk|rk)_(?:live|test)_[A-Za-z0-9]{16,}",
        "whsec_[A-Za-z0-9]{16,}",
        "gh[pousr]_[A-Za-z0-9]{20,}",
        "github_pat_[A-Za-z0-9_]{22,}",
        "glpat-[A-Za-z0-9_\\-]{20,}",
        "hf_[A-Za-z0-9]{20,}",
        "npm_[A-Za-z0-9]{20,}",
        "pypi-[A-Za-z0-9_\\-]{20,}",
        "AIza[0-9A-Za-z\\-_]{25,}",
        "(?:AKIA|ASIA)[0-9A-Z]{16}",
        "xox[baprs]-[0-9A-Za-z\\-]{12,}",
        "gsk_[A-Za-z0-9]{20,}",
        "xai-[A-Za-z0-9]{20,}",
        "(?i:bearer|basic)\\s+[A-Za-z0-9\\-_.+/=]{16,}",
        "eyJ[A-Za-z0-9_\\-]{10,}\\.[A-Za-z0-9_\\-]{10,}\\.[A-Za-z0-9_\\-]{10,}",
        "\\b\\d{3}-\\d{2}-\\d{4}\\b",
    ).joinToString("|"))

    private val card = Regex("\\b\\d(?:[ \\-]?\\d){12,18}\\b")

    private fun luhn(digits: String): Boolean {
        var sum = 0
        digits.reversed().forEachIndexed { i, c ->
            var v = c - '0'
            if (i % 2 == 1) { v *= 2; if (v > 9) v -= 9 }
            sum += v
        }
        return sum % 10 == 0
    }

    private fun isCard(candidate: String): Boolean {
        val d = candidate.filter(Char::isDigit)
        return d.length in 13..19 && d[0] in '2'..'6' && luhn(d)
    }

    /** Text with API keys, tokens, private keys, credentialed links, SSNs and card numbers masked. */
    fun redact(text: String): String {
        if (text.length < 11) return text
        val masked = secret.replace(text, "[hidden secret]")
        return card.replace(masked) { if (isCard(it.value)) "[hidden card]" else it.value }
    }

    fun holdsSecret(text: String): Boolean = redact(text) != text

    private val privateApps = setOf(
        // Password managers and authenticators
        "com.x8bit.bitwarden", "com.agilebits.onepassword", "com.lastpass.lpandroid", "com.dashlane",
        "com.callpod.android_apps.keeper", "proton.android.pass", "com.nordpass.android.app.password.manager",
        "keepass2android.keepass2android", "com.kunzisoft.keepass.free", "com.google.android.apps.authenticator2",
        "com.azure.authenticator", "com.authy.authy",
        // Payments and money
        "com.paypal.android.p2pmobile", "com.venmo", "com.squareup.cash", "com.revolut.revolut", "com.transferwise.android",
        "net.one97.paytm", "com.phonepe.app", "com.google.android.apps.nbu.paisa.user", "in.org.npci.upiapp",
        "in.amazon.mShop.android.shopping.pay", "com.mobikwik_new", "com.dreamplug.androidapp",
        "com.sbi.lotusintouch", "com.sbi.SBIFreedomPlus", "com.snapwork.hdfc", "com.csam.icici.bank.imobile",
        "com.axis.mobile", "com.msf.kbank.mobile", "com.chase.sig.android", "com.wf.wellsfargomobile",
        "com.infonow.bofa", "com.konylabs.capitalone", "com.citi.citimobile",
        "com.coinbase.android", "com.binance.dev", "com.kraken.trade", "com.robinhood.android",
        "com.zerodha.kite3", "com.nextbillion.groww", "in.upstox.app",
    )

    private val browsers = setOf(
        "com.android.chrome", "com.chrome.beta", "org.mozilla.firefox", "com.microsoft.emmx", "com.brave.browser",
        "com.sec.android.app.sbrowser", "com.opera.browser", "com.duckduckgo.mobile.android", "com.vivaldi.browser",
        "com.kiwibrowser.browser",
    )

    private val privateSites = listOf(
        "1password", "bitwarden", "lastpass", "dashlane", "passwords.google", "keeper security", "proton pass",
        "paypal", "dashboard.stripe", "wise.com", "venmo", "cash.app", "revolut", "payoneer",
        "netbanking", "net banking", "online banking", "internet banking", "bankofamerica", "bank of america",
        "chase.com", "wellsfargo", "wells fargo", "citibank", "capitalone", "capital one", "hsbc", "barclays",
        "santander", "hdfcbank", "hdfc bank", "icicibank", "icici bank", "onlinesbi", "axisbank", "axis bank",
        "kotak.com", "paytm.com", "phonepe.com", "coinbase", "binance", "kraken.com", "robinhood", "zerodha", "groww",
    )

    private val apps = privateApps.map { it.lowercase() }.toSet()

    fun isBrowser(packageName: String) = packageName.lowercase() in browsers

    /** A screen that must never be shared: password managers, banks and payment pages.
     *  For a browser, [address] is the text of its address bar. */
    fun isPrivate(packageName: String, address: String = ""): Boolean {
        val pkg = packageName.lowercase()
        if (pkg in apps || pkg.contains("bank") || pkg.contains(".upi")) return true
        if (pkg !in browsers) return false
        val a = address.lowercase()
        return a.isNotBlank() && privateSites.any(a::contains)
    }
}
