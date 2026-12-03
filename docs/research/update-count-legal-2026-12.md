# Counting app requests without consent: § 25 TDDDG reasoning

Date: 2026-12-03. Task (release manager, before 0.2.113): write down why the
count through the update check needs no consent, check the privacy page, and
decide: fine without consent, or an opt-out switch as a safety net. It covers
the three counts that come from the app's own requests: update checks
(`app_check`), counter reads (`app_ping`), model downloads
(`model_download`). Not legal advice; a reading of the sources below.

## Result

1. **The first build (40d51378, merged as 74958f88b) went too far.** The
   update URL carried `?v={{current_version}}&t={{target}}&a={{arch}}`, and
   the Worker kept a daily number made from the IP address. Both are a
   problem:
   - The app's version and system type were read on the Mac and sent only
     for the count. The update itself doesn't need them: `latest.json` is a
     static file and the app compares versions itself. DSK Rz. 24: actively
     reading a device's properties and sending them to a server is access
     under § 25(1). So the "second view" (the reading happens anyway for the
     update) doesn't hold.
   - EDPB 2/2023 para. 55: using the IP address that comes from the user's
     device is "gaining access" under Art. 5(3) ePrivacy (§ 25 TDDDG), even
     though the IP is sent anyway to make the connection (footnote 28: the
     tracking use is "additional to and independent of" that). A daily
     visitor number made from it is such a use.
2. **Fixed in this branch:** the URL has no parameters; the Worker sends one
   event per request under the fixed id `sokki-app` and keeps nothing from
   the request (no IP, no number from it, no version, no country). Same for
   `/total` reads and model downloads (only the file name, which is what the
   request asks for).
3. **Why that needs no consent:** what remains is what DSK Rz. 88 describes
   as the plain form of audience measurement: "bei jedem Abruf einer Seite
   den Zähler für diese Seite um Eins zu erhöhen" or counting from log files
   "ohne personenbezogene Daten". Nothing is stored on the Mac and nothing
   is read from it beyond the request the user's own feature makes
   (updates on, the "Your data" total, a model they picked). Those requests
   are strictly necessary for the service the user asked for (§ 25(2) Nr. 2),
   and the count happens afterwards on our server without any information
   from the device. With no personal data in the count, the GDPR doesn't
   apply to it either. Cloudflare sees the IP to deliver the answer, as for
   every request; that is covered by the existing privacy text.
4. **Remaining risk:** DSK Rz. 90 says even a simple visitor count is "nicht
   per se" part of the basic service; it depends on the purpose. Our purpose
   is knowing how many copies run and which models are used, to keep Sokki
   working and decide what to build: no ads, no profiles, no third party
   evaluating it. Rz. 89: a verdict holds only for this exact configuration.
   Adding any field from the request (version, country, a per-Mac number)
   reopens the question.
5. **Opt-out switch: not recommended.** An opt-out is not consent, so it
   doesn't cure a § 25 problem if there were one, and with a plain count
   there is nothing personal to object to (Art. 21 GDPR needs personal
   data). Users who want no update checks at all can turn them off in
   Settings › Debug › Check for Updates.
6. **Privacy page (website/privacy/index.html):** rewritten to say exactly
   this: the question carries nothing about the user or the Mac; sokki.org
   adds one to a count and keeps nothing else (updates, counter reads, model
   downloads with the file name only).
7. **Cost:** the counts are requests, not Macs. A running Mac checks for
   updates a minute after start and every 4 hours, and reads `/total` every
   6 hours, so the numbers show trend and scale, not exact users.
8. **Website (CEO decision 3.12., before the launch):** the website counter
   made a daily visitor number from IP and user agent, plus country,
   browser, OS and device. Same question as above (EDPB para. 55), so it is
   now a plain count too: page, referring domain, link tag, fixed id
   `sokki-website`. Cost: no "visitors", only page views; sources come from
   the referrer per page view.
9. **Storage on the device (checked 3.12. with Playwright on /, /get/,
   /sponsor/, /privacy/):** no cookies, localStorage or sessionStorage from
   sokki.org, and no PostHog script anywhere (PostHog only gets events from
   the Workers). One finding: /sponsor/ loaded Paddle's script with the page,
   and it set a cookie `__cf_bm` on .paddle.com before anyone clicked buy.
   Now Paddle's script loads on the first click on a tier (tested: no
   request to Paddle on load, one after the click, the checkout opens). The
   checkout's own cookies then belong to a service the user asked for.
10. **Still open, needs Robin's Cloudflare login:** the privacy page says
    Cloudflare "may ask your browser to report connection errors" (Network
    Error Logging). NEL makes the browser store a reporting policy, which is
    storage on the device for Cloudflare's purpose. Turning NEL off for the
    zone (Cloudflare dashboard › Network, or the zone setting `nel`) would
    remove it; the sentence can go then. Email obfuscation is a script that
    stores nothing.

## The website: no cookie (Robin, 3.12. evening)

Robin first chose a cookie with consent to see returning visitors and
reading time, then dropped it the same evening: sokki.org stays without
cookies, scripts or storage on the device. What it adds without consent: a
counting pixel per page (`/px`, DSK Rz. 88) to tell rendered views from bots,
and the internal referrer path for page-to-page counts. Returning visitors
and time on page aren't measured.

## The three counts in detail

| Count | Request | What the Worker sends to PostHog | Per-Mac dedup |
|---|---|---|---|
| `app_check` | `GET sokki.org/update/latest.json`, no query | event, time, fixed id `sokki-app` | none |
| `app_ping` | `GET <counter>/total`, as before | event, time, fixed id `sokki-app` | none |
| `model_download` | `GET sokki.org/dl?u=<model url>` | event, time, file name, HF repo, fixed id `sokki-app` | none |
| `$pageview`, clicks | the page itself | page, referring domain, link tag, fixed id `sokki-website` | none |

No count is deduplicated per Mac or visitor, so no IP address, hash or salt
is processed for counting; Cloudflare still sees the IP to deliver every
response, as before. The first `/total` ping (live 3.12. ~19:20–19:45 UTC)
did make a daily number from a salted IP hash; it was replaced the same
evening, its salt row in D1 deleted (`DELETE FROM cache WHERE key LIKE
'salt:%'`, 1 row), and the few events it produced carry only that number,
which can't be traced back without the salt.

## Model downloads through sokki.org/dl: speed and fallback

Measured 3.12.2026 from the Mac, `curl -L -r 0-0`, five runs each, time to
the first byte:

| File | Direct | Through sokki.org/dl |
|---|---|---|
| Hugging Face (Qwen3-4B Q4_K_M) | 0.25–0.52 s, median 0.31 s | 0.34–0.43 s, median 0.38 s |
| blob.handy.computer (ggml-small) | 0.05–0.29 s, median 0.06 s | 0.12–0.29 s, median 0.14 s |

So the link adds about 0.07–0.08 s once per download, nothing per byte (the
file comes straight from the host after the 302). Resumed downloads keep
working through the redirect (206 with the right Content-Range).

Fallback: any error from the link (connect failure, timeout, 403, 5xx)
makes the app download directly from the host. The link attempt has its own
5 s limit (`sokki_engine::download_link::VIA_TIMEOUT`): connect and response
for ureq (LLM, embedding), the whole request for reqwest (URL/mirror speech
models), so an unreachable sokki.org costs at most 5 s before the direct
download starts, instead of the 15–30 s connect timeouts of the hosts.
In setup, the speech model is a catalog model fetched with hf-hub and doesn't
use the link; a language model picked there does, at about +0.08 s once.

The measurement's ten requests are in the model_download count of 3.12.

## Sources

- DSK, Orientierungshilfe für Anbieter:innen von digitalen Diensten, Version
  1.2, November 2024, Rz. 21–26, 87–90:
  https://datenschutzkonferenz-online.de/media/oh/OH_Digitale_Dienste.pdf
- EDPB Guidelines 2/2023 on the Technical Scope of Art. 5(3) ePrivacy
  Directive, version 2.0, 16 Oct 2024, paras. 33–34, 53–56, footnote 28:
  https://www.edpb.europa.eu/our-work-tools/our-documents/guidelines/guidelines-22023-technical-scope-art-53-eprivacy-directive_en
- § 25 TDDDG: https://www.gesetze-im-internet.de/ttdsg/__25.html
- Art. 21 GDPR: https://gdpr-info.eu/art-21-gdpr/
- Cloudflare Network Error Logging: https://developers.cloudflare.com/network-error-logging/
- tauri-plugin-updater 2.10.1 `updater.rs`: placeholders are only filled when
  the endpoint URL contains them; `latest.json` needs none.
