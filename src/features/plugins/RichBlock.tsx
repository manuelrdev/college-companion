import { useEffect, useRef, useState } from "react";
import { Code, Eye } from "lucide-react";
import { safeSvg } from "../chat/MarkdownMessage";
import { renderTikz } from "./tikz";

export const richLanguages = ["smiles", "abc", "tikz"] as const;
export type RichLanguage = (typeof richLanguages)[number];
const labels: Record<RichLanguage, string> = {
  smiles: "Chemical structure",
  abc: "Music notation",
  tikz: "Diagram",
};

/**
 * Renders smiles / abc / tikz blocks locally (bundled libraries, no network,
 * CSP-safe SVG). Errors fall back to the source with a short message.
 */
export function RichBlock({
  language,
  source,
}: {
  language: RichLanguage;
  source: string;
}) {
  const target = useRef<HTMLDivElement>(null);
  const [raw, setRaw] = useState(false);
  const [error, setError] = useState("");
  useEffect(() => {
    const element = target.current;
    if (raw || !element) return;
    let cancelled = false;
    setError("");
    element.replaceChildren();
    const fail = (e: unknown) =>
      !cancelled &&
      setError(
        e instanceof Error ? e.message : "This block could not be drawn.",
      );
    (async () => {
      if (source.length > 20_000)
        throw new Error("This block is too large to draw.");
      if (language === "tikz") {
        element.innerHTML = safeSvg(renderTikz(source));
      } else if (language === "abc") {
        const abcjs = await import("abcjs");
        if (cancelled) return;
        const tunes = abcjs.renderAbc(element, source, {
          responsive: "resize",
          add_classes: true,
          foregroundColor: "currentColor",
        });
        if (!tunes.length || tunes[0].warnings?.length)
          throw new Error(
            tunes[0]?.warnings?.[0]?.replace(/<[^>]*>/g, "") ??
              "This music notation could not be read.",
          );
      } else {
        const { default: SmilesDrawer } = await import("smiles-drawer");
        if (cancelled) return;
        const smiles = source.trim().split(/\s+/)[0];
        await new Promise<void>((resolve, reject) =>
          SmilesDrawer.parse(
            smiles,
            (tree) => {
              const svg = document.createElementNS(
                "http://www.w3.org/2000/svg",
                "svg",
              );
              element.replaceChildren(svg);
              new SmilesDrawer.SvgDrawer({ width: 360, height: 240 }).draw(
                tree,
                svg,
                "dark",
              );
              resolve();
            },
            () => reject(new Error("This SMILES string is not valid.")),
          ),
        );
      }
    })().catch(fail);
    return () => {
      cancelled = true;
    };
  }, [language, source, raw]);
  return (
    <figure className={`rich-block ${language}`}>
      <figcaption>
        <span>{labels[language]}</span>
        <button
          className="text-link"
          aria-pressed={raw}
          onClick={() => setRaw((v) => !v)}
        >
          {raw ? <Eye size={12} /> : <Code size={12} />}{" "}
          {raw ? "Show rendered" : "View source"}
        </button>
      </figcaption>
      {raw || error ? (
        <>
          {error && (
            <p className="rich-block-error">{error} Showing the source.</p>
          )}
          <pre>
            <code>{source}</code>
          </pre>
        </>
      ) : (
        <div ref={target} className="rich-block-canvas" />
      )}
    </figure>
  );
}
