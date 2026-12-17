import React, { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { X } from "lucide-react";
import {
  commands,
  type DomainAsk,
  type KnownTag,
  type PersonTagInfo,
} from "@/bindings";
import { notify } from "@/stores/noticeStore";

/** How a tag reads: `internal` / `external` in the app's language. */
export function useTagLabel() {
  const { t } = useTranslation();
  return (tag: string) =>
    tag === "internal"
      ? t("speakers.tags.internal")
      : tag === "external"
        ? t("speakers.tags.external")
        : tag;
}

/** The tag a person's row in a list shows: their first own or domain tag,
 * else "internal" (external is the usual case, so it stays quiet). */
export function rowTag(tags: PersonTagInfo[]): PersonTagInfo | null {
  return (
    tags.find((x) => x.source !== "auto") ??
    tags.find((x) => x.source === "auto" && x.tag === "internal") ??
    null
  );
}

/** A small tag chip, as in a list row. */
export const TagChip: React.FC<{ tag: PersonTagInfo }> = ({ tag }) => {
  const label = useTagLabel();
  return (
    <span
      className={`inline-flex items-center h-[19px] px-1.5 rounded-[5px] text-[11px] shrink-0 ${
        tag.source === "auto"
          ? tag.tag === "internal"
            ? "border border-dashed border-moss/60 text-moss"
            : "border border-dashed border-ink-3 text-ink-2"
          : "bg-logo-primary/15 text-text"
      }`}
    >
      {label(tag.tag)}
    </span>
  );
};

/** Every tag in use, for suggestions. */
export function useKnownTags(reloadKey: unknown) {
  const [known, setKnown] = useState<KnownTag[]>([]);
  useEffect(() => {
    let live = true;
    void commands
      .knownTags()
      .then((k) => {
        if (live && Array.isArray(k)) setKnown(k);
      })
      .catch(() => {});
    return () => {
      live = false;
    };
  }, [reloadKey]);
  return known;
}

/** A person's tags (design B, Robin 2026-12-02): the automatic
 * internal/external chip dashed (a click turns it around), their own and
 * their domain's tags in blue with ×, "+ Tag" with suggestions, and after a
 * new tag the question whether it holds for their whole email domain. */
export const PersonTags: React.FC<{
  name: string;
  tags: PersonTagInfo[];
  /** Smaller, for the speaker card in a meeting. */
  compact?: boolean;
  /** The automatic chip's explanation under the row. */
  hint?: boolean;
  onChange: (tags: PersonTagInfo[]) => void;
  /** Told after each save: null once Sokki kept it, else the error and a
   * retry. Given, it says the outcome itself (the speaker card, at the
   * field); without it a failure is a notice. */
  onSaved?: (error: string | null, retry: () => void) => void;
}> = ({ name, tags, compact, hint, onChange, onSaved }) => {
  const { t } = useTranslation();
  const label = useTagLabel();
  const [adding, setAdding] = useState(false);
  const [typed, setTyped] = useState("");
  const [sel, setSel] = useState(0);
  const [ask, setAsk] = useState<DomainAsk | null>(null);
  const known = useKnownTags(tags);
  const input = useRef<HTMLInputElement>(null);

  const manual = tags.filter((x) => x.source === "manual").map((x) => x.tag);
  const auto = tags.find((x) => x.source === "auto") ?? null;
  const first = name.trim().split(" ")[0] || name;

  const failed = (detail: string, retry: () => void) =>
    onSaved
      ? onSaved(detail, retry)
      : notify({ title: t("speakers.saveFailed"), detail, level: "error" });

  const save = async (
    next: string[],
    optimistic: PersonTagInfo[],
  ): Promise<void> => {
    onChange(optimistic);
    const r = await commands
      .setPersonTags(name, next)
      .catch((e: unknown) => ({ status: "error" as const, error: String(e) }));
    if (r.status !== "ok") {
      onChange(tags);
      failed(r.error, () => void save(next, optimistic));
      return;
    }
    onChange(r.data.tags);
    setAsk(r.data.ask);
    onSaved?.(null, () => {});
  };

  const add = (raw: string) => {
    const tag = raw
      .trim()
      .replace(/^#/, "")
      .trim()
      .toLowerCase()
      .split(/\s+/)
      .join("-");
    setTyped("");
    setSel(0);
    setAdding(false);
    if (!tag || tags.some((x) => x.tag === tag)) return;
    void save(
      [...manual, tag],
      [...tags, { tag, source: "manual", domain: null }],
    );
  };

  const remove = (tag: PersonTagInfo) => {
    if (tag.source === "domain" && tag.domain) {
      onChange(tags.filter((x) => x !== tag));
      void commands.removeDomainTag(tag.domain, tag.tag).then((r) => {
        if (r.status !== "ok") {
          onChange(tags);
          failed(r.error, () => remove(tag));
        } else onSaved?.(null, () => {});
      });
      return;
    }
    void save(
      manual.filter((x) => x !== tag.tag),
      tags.filter((x) => x !== tag),
    );
  };

  /** The dashed chip turns around: external becomes internal (a contractor
   * on their own domain), internal becomes external. */
  const flip = () => {
    if (!auto) return;
    const other = auto.tag === "internal" ? "external" : "internal";
    void save(
      [...manual, other],
      [
        ...tags.filter((x) => x !== auto),
        { tag: other, source: "manual", domain: null },
      ],
    );
  };

  const answer = async (yes: boolean) => {
    if (!ask) return;
    const a = ask;
    setAsk(null);
    const r = await commands.answerDomainTag(a.domain, a.tag, yes);
    if (r.status !== "ok") {
      setAsk(a);
      failed(r.error, () => void answer(yes));
      return;
    }
    onSaved?.(null, () => {});
    if (yes) {
      const p = await commands.personTags(name).catch(() => null);
      if (Array.isArray(p)) onChange(p);
    }
  };

  const q = typed.trim().toLowerCase();
  const suggestions = known
    .filter((k) => !tags.some((x) => x.tag === k.tag))
    // internal/external come from the domain; offered only when typed.
    .filter((k) => q || (k.tag !== "internal" && k.tag !== "external"))
    .filter(
      (k) =>
        !q || k.tag.startsWith(q) || label(k.tag).toLowerCase().startsWith(q),
    )
    .slice(0, 5);
  const exact = suggestions.some((k) => k.tag === q);
  const options: { tag: string; sub: string }[] = [
    ...suggestions.map((k) => ({
      tag: k.tag,
      sub: k.people ? t("speakers.tags.people", { count: k.people }) : "",
    })),
    ...(q && !exact ? [{ tag: q, sub: "" }] : []),
  ];

  const h = compact ? "h-[22px] text-[11.5px]" : "h-6 text-[12px]";
  const chip = `inline-flex items-center gap-1 ${h} px-2 rounded-md`;

  return (
    <div className="flex flex-col gap-2">
      <div className="flex flex-wrap items-center gap-1.5">
        {auto && (
          <button
            type="button"
            onClick={flip}
            title={t("speakers.tags.autoTitle")}
            className={`${chip} cursor-pointer border border-dashed ${
              auto.tag === "internal"
                ? "border-moss/60 text-moss"
                : "border-ink-3 text-ink-2"
            }`}
          >
            {label(auto.tag)}
            {auto.domain && !compact && (
              <span className="text-ink-3">{`· ${auto.domain}`}</span>
            )}
          </button>
        )}
        {tags
          .filter((x) => x.source !== "auto")
          .map((x) => (
            <span
              key={`${x.source}:${x.tag}`}
              className={`${chip} bg-logo-primary/15 text-text`}
            >
              {label(x.tag)}
              {x.source === "domain" && x.domain && (
                <span className="text-ink-3">{`· @${x.domain}`}</span>
              )}
              <button
                type="button"
                onClick={() => remove(x)}
                aria-label={
                  x.source === "domain" && x.domain
                    ? t("speakers.tags.removeDomain", {
                        tag: label(x.tag),
                        domain: x.domain,
                      })
                    : t("speakers.tags.remove", { tag: label(x.tag) })
                }
                title={
                  x.source === "domain" && x.domain
                    ? t("speakers.tags.removeDomain", {
                        tag: label(x.tag),
                        domain: x.domain,
                      })
                    : undefined
                }
                className="text-ink-3 hover:text-text cursor-pointer"
              >
                <X width={11} height={11} />
              </button>
            </span>
          ))}
        {adding ? (
          <input
            ref={input}
            autoFocus
            value={typed}
            aria-label={t("speakers.tags.placeholder")}
            placeholder={t("speakers.tags.placeholder")}
            onChange={(e) => {
              setTyped(e.target.value);
              setSel(0);
            }}
            onKeyDown={(e) => {
              if (e.key === "ArrowDown") {
                e.preventDefault();
                setSel((s) => Math.min(s + 1, options.length - 1));
              } else if (e.key === "ArrowUp") {
                e.preventDefault();
                setSel((s) => Math.max(s - 1, 0));
              } else if (e.key === "Enter") {
                e.preventDefault();
                e.stopPropagation();
                const o = options[sel];
                add(o ? o.tag : typed);
              } else if (e.key === "Escape") {
                e.stopPropagation();
                setTyped("");
                setAdding(false);
              } else if (e.key === "Backspace" && !typed) {
                e.stopPropagation();
              }
            }}
            onBlur={() => {
              // A click on a suggestion lands first (mousedown).
              setTimeout(() => {
                setAdding(false);
                setTyped("");
              }, 120);
            }}
            className={`${h} w-28 px-2 rounded-md bg-wash border border-logo-primary text-text placeholder:text-ink-3 focus:outline-none`}
          />
        ) : (
          <button
            type="button"
            onClick={() => setAdding(true)}
            className={`${chip} text-accent-ink hover:bg-wash cursor-pointer`}
          >
            {t("speakers.tags.add")}
          </button>
        )}
      </div>
      {adding && options.length > 0 && (
        <div
          role="listbox"
          aria-label={t("speakers.tags.placeholder")}
          className="flex flex-col p-1 rounded-lg bg-wash border border-line"
        >
          {options.map((o, i) => (
            <button
              key={o.tag}
              type="button"
              role="option"
              aria-selected={i === sel}
              onMouseDown={(e) => {
                e.preventDefault();
                add(o.tag);
              }}
              onMouseEnter={() => setSel(i)}
              className={`flex items-center gap-2 h-7 px-2 rounded-md text-start text-[12.5px] cursor-pointer ${
                i === sel ? "bg-background-ui text-white" : "text-text"
              }`}
            >
              {o.sub || exact || o.tag !== q
                ? label(o.tag)
                : t("speakers.tags.create", { tag: o.tag })}
              {o.sub && (
                <span
                  className={`ms-auto text-[11px] ${i === sel ? "text-white/80" : "text-ink-3"}`}
                >
                  {o.sub}
                </span>
              )}
            </button>
          ))}
        </div>
      )}
      {hint && auto?.domain && !ask && (
        <p className="text-[12px] text-ink-3">
          {auto.tag === "internal"
            ? t("speakers.tags.autoHintInternal", { domain: auto.domain })
            : t("speakers.tags.autoHintExternal", { domain: auto.domain })}
        </p>
      )}
      {ask && (
        <div
          role="group"
          aria-label={t("speakers.tags.askLabel")}
          className="flex flex-col gap-2 p-3 rounded-[10px] border border-logo-primary bg-logo-primary/10"
        >
          <p className="text-[13px] text-text">
            {ask.tag === "internal"
              ? t("speakers.tags.askInternal", { domain: ask.domain })
              : t("speakers.tags.askTag", {
                  tag: label(ask.tag),
                  domain: ask.domain,
                })}
          </p>
          <p className="text-[12px] text-ink-2">
            {ask.tag === "internal"
              ? t("speakers.tags.askInternalWhy")
              : ask.others.length > 0
                ? t("speakers.tags.askOthers", {
                    names: ask.others.slice(0, 3).join(", "),
                  })
                : t("speakers.tags.askNew")}
          </p>
          <div className="flex flex-wrap gap-2">
            <button
              type="button"
              onClick={() => void answer(true)}
              className="h-7 px-3 rounded-md bg-background-ui text-white text-[12.5px] font-semibold cursor-pointer"
            >
              {t("speakers.tags.yesAll", { domain: ask.domain })}
            </button>
            <button
              type="button"
              onClick={() => void answer(false)}
              className="h-7 px-3 rounded-md border border-line-strong text-text text-[12.5px] font-semibold cursor-pointer hover:bg-wash"
            >
              {t("speakers.tags.noOnly", { name: first })}
            </button>
          </div>
        </div>
      )}
    </div>
  );
};
