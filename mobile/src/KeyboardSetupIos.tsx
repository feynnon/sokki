import { useEffect, useState } from "react";
import { iosState, keyboard } from "./ios";

/** Voice typing in every app, on an iPhone: switch on the Sokki keyboard with
 * Full Access, allow the microphone, then choose it once with the globe key.
 * iOS lets no app do these for the person; it opens the right page. */
export function KeyboardSetupIos() {
  const [s, setS] = useState(iosState);
  useEffect(() => {
    const look = () => setS(iosState());
    window.addEventListener("sokki-ios", look);
    return () => window.removeEventListener("sokki-ios", look);
  }, []);
  const [text, setText] = useState("");
  if (!s) return null;
  const on = s.keyboard !== "off";

  const field = (
    <textarea
      className="kb-try"
      aria-label="Try the keyboard"
      placeholder="Tap here, hold the globe key 🌐 and choose Sokki"
      rows={2}
      value={text}
      onChange={(e) => setText(e.target.value)}
    />
  );

  if (s.keyboard === "active" && s.micAllowed)
    return (
      <section className="kb kb-done">
        <p className="kb-title">Sokki keyboard is on</p>
        <p className="muted small">
          Tap the mic at the top right of the keyboard to speak into any app.
          Hold the globe key to switch keyboards.{" "}
          <button className="link inline" onClick={keyboard.openSettings}>
            Keyboard settings
          </button>
        </p>
        <label className="switch-row">
          <span>Suggest words while typing</span>
          <input
            type="checkbox"
            checked={s.suggestions}
            onChange={(e) => {
              const suggestions = e.target.checked;
              setS({ ...s, suggestions });
              keyboard.suggest(suggestions);
            }}
          />
        </label>
        {field}
      </section>
    );

  return (
    <section className="kb">
      <p className="kb-title">Speak into any app</p>
      <p className="muted small">
        The Sokki keyboard types like a normal keyboard and has a mic at the top
        right. Set it up once:
      </p>
      <button
        className={s.micAllowed ? "secondary" : "primary"}
        disabled={s.micAllowed}
        onClick={keyboard.allowMic}
      >
        {s.micAllowed ? "1. Microphone allowed ✓" : "1. Allow the microphone"}
      </button>
      <button
        className={s.micAllowed && !on ? "primary" : "secondary"}
        disabled={on}
        onClick={keyboard.openSettings}
      >
        {on ? "2. Turned on ✓" : "2. Turn on the Sokki keyboard"}
      </button>
      {!on && (
        <p className="muted small">
          In Settings, tap Keyboards, switch on Sokki and Allow Full Access.
          Apple warns that a keyboard can read what you type: Sokki keeps
          everything on your phone and your own Mac.
        </p>
      )}
      {on && (
        <>
          <p className="muted small">
            3. Try it here. If its mic asks for Full Access, switch that on in{" "}
            <button className="link inline" onClick={keyboard.openSettings}>
              Settings
            </button>
            .
          </p>
          {field}
        </>
      )}
    </section>
  );
}
