import { useEffect, useState, type ReactNode } from "react";
import { openUrl } from "@tauri-apps/plugin-opener";

/** What scripts/licenses.ts collects in every iPhone build. */
export interface Licenses {
  /** The license of Sokki for iPhone itself. */
  sokki: string;
  /** ios/THIRD_PARTY.md: whose work Sokki builds on. */
  thirdParty: string;
  /** Every library inside, by license text. */
  libraries: { names: string[]; text: string }[];
  /** Libraries that name their license but bring no text of it. */
  withoutText: string[];
}

const SOURCE = "https://github.com/feynnon/sokki";

function Link({ to, children }: { to: string; children: ReactNode }) {
  return (
    <a
      className="link inline"
      href={to}
      onClick={(e) => {
        e.preventDefault(); // in the browser, not in the app's own page
        void openUrl(to);
      }}
    >
      {children}
    </a>
  );
}

/** A line of Markdown: links and `code`. */
function Line({ text }: { text: string }) {
  return text.split(/(\[[^\]]+\]\([^)]+\)|`[^`]+`)/).map((part, i) => {
    const link = /^\[([^\]]+)\]\(([^)]+)\)$/.exec(part);
    if (link)
      return (
        <Link key={i} to={link[2]}>
          {link[1]}
        </Link>
      );
    return part.startsWith("`") ? part.slice(1, -1) : part;
  });
}

function Text({ title, children }: { title: string; children: string }) {
  return (
    <details>
      <summary>{title}</summary>
      <pre className="transcript">{children}</pre>
    </details>
  );
}

/** THIRD_PARTY.md, as much Markdown as it uses: headings, paragraphs, one
 * table (each row becomes a paragraph) and indented license texts. */
function ThirdParty({ md }: { md: string }) {
  const blocks = md.split(/\n{2,}(?! {4})/).slice(1); // without the title
  return blocks.map((block, i) => {
    if (block.startsWith("## ")) {
      const [head, ...text] = block.split("\n");
      const title = head.slice(3);
      return text.length ? (
        <Text key={i} title={title}>
          {text.join("\n").replace(/^ {4}/gm, "").trim()}
        </Text>
      ) : (
        <h3 key={i}>{title}</h3>
      );
    }
    if (block.startsWith("|"))
      return block
        .split("\n")
        .slice(2)
        .map((row) => {
          const cells = row.split("|").map((c) => c.trim());
          return (
            <p key={row}>
              <Line text={cells[1]} />
              <br />
              <span className="muted">
                <Line text={cells[3]} />
              </span>
            </p>
          );
        });
    return (
      <p key={i}>
        <Line text={block} />
      </p>
    );
  });
}

export function LicensesView({ onBack }: { onBack: () => void }) {
  const [all, setAll] = useState<Licenses | "missing" | null>(null);
  useEffect(() => {
    window.scrollTo(0, 0);
    fetch("/licenses.json")
      .then((r) => r.json() as Promise<Licenses>)
      .then(setAll, () => setAll("missing"));
  }, []);
  return (
    <main className="page licenses" data-testid="licenses">
      <header className="top">
        <button className="link" onClick={onBack}>
          ‹ Back
        </button>
      </header>
      <h1>Licenses</h1>
      <p>
        Sokki for iPhone is free software under the GNU General Public License
        3.0. Its source code is on <Link to={SOURCE}>GitHub</Link>.
      </p>
      {all === "missing" && (
        <p>
          The license texts are missing from this build. They are{" "}
          <Link to={`${SOURCE}/blob/main/mobile/ios/THIRD_PARTY.md`}>
            on GitHub
          </Link>
          .
        </p>
      )}
      {all && all !== "missing" && (
        <>
          <Text title="GNU General Public License 3.0">{all.sokki}</Text>
          <h2>Sokki builds on</h2>
          <ThirdParty md={all.thirdParty} />
          <h2>Libraries</h2>
          {all.libraries.map((l) => (
            <Text key={l.text} title={l.names.join(", ")}>
              {l.text}
            </Text>
          ))}
          <h3>Without a license text of their own</h3>
          {all.withoutText.map((l) => (
            <p key={l} className="muted small">
              {l}
            </p>
          ))}
        </>
      )}
    </main>
  );
}
