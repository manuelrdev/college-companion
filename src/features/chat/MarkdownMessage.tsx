import { useEffect, useId, useState } from "react";
import Markdown from "react-markdown";
import remarkGfm from "remark-gfm";
import remarkMath from "remark-math";
import rehypeKatex from "rehype-katex";
import rehypeHighlight from "rehype-highlight";
import DOMPurify from "dompurify";
import "katex/dist/katex.min.css";
import { aiApi } from "../../lib/ai";
import { errorMessage } from "../../lib/ipc";
import type { Citation } from "../../lib/study-contracts";
import { useThemeTokens } from "../themes/ThemeProvider";
import { normalizeMath } from "./math";
import { usePlugins } from "../plugins/PluginsContext";
import {
  RichBlock,
  richLanguages,
  type RichLanguage,
} from "../plugins/RichBlock";
import { RunnableCode } from "../plugins/RunnableCode";
import { runnableLanguages } from "../../lib/plugins";

export function safeSvg(value: string) {
  if (value.length > 250000) return "";
  const clean = DOMPurify.sanitize(value, {
    USE_PROFILES: { svg: true, svgFilters: true },
    FORBID_TAGS: [
      "style",
      "script",
      "foreignObject",
      "iframe",
      "image",
      "use",
      "a",
      "animate",
      "animateMotion",
      "animateTransform",
      "set",
    ],
    FORBID_ATTR: ["style", "onload", "onclick", "onerror"],
    ALLOW_DATA_ATTR: false,
  });
  const document = new DOMParser().parseFromString(clean, "image/svg+xml");
  if (
    document.querySelector("parsererror") ||
    document.documentElement.tagName.toLowerCase() !== "svg"
  )
    return "";
  for (const element of document.querySelectorAll("*")) {
    for (const attribute of Array.from(element.attributes)) {
      if (
        attribute.value.includes("\\") ||
        attribute.name.toLowerCase().startsWith("on") ||
        ((attribute.name === "href" || attribute.name === "xlink:href") &&
          !attribute.value.startsWith("#")) ||
        /url\s*\(\s*['"]?(?!#)/i.test(attribute.value)
      )
        element.removeAttribute(attribute.name);
    }
  }
  return new XMLSerializer().serializeToString(document.documentElement);
}
function Diagram({ source, svg = false }: { source: string; svg?: boolean }) {
  const tokens = useThemeTokens();
  const rawId = useId();
  const id = "diagram" + rawId.replace(/[^a-z0-9]/gi, "");
  const [html, setHtml] = useState("");
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    let alive = true;
    setHtml("");
    setFailed(false);
    if (source.length > 20000) {
      setFailed(true);
      return;
    }
    if (svg) {
      const clean = safeSvg(source);
      setHtml(clean);
      setFailed(!clean);
      return;
    }
    void import("mermaid")
      .then(async ({ default: mermaid }) => {
        mermaid.initialize({
          startOnLoad: false,
          securityLevel: "strict",
          htmlLabels: false,
          suppressErrorRendering: true,
          maxTextSize: 20000,
          maxEdges: 200,
          flowchart: { htmlLabels: false },
          theme: "base",
          themeVariables: {
            primaryColor: tokens?.["--accent-soft"] ?? "#181c25",
            primaryTextColor: tokens?.["--text-primary"] ?? "#e8e7eb",
            primaryBorderColor: tokens?.["--accent-primary"] ?? "#b4a1dc",
            secondaryColor: tokens?.["--bg-surface"] ?? "#181c25",
            secondaryTextColor: tokens?.["--text-primary"] ?? "#e8e7eb",
            tertiaryColor: tokens?.["--bg-elevated"] ?? "#20232c",
            tertiaryTextColor: tokens?.["--text-primary"] ?? "#e8e7eb",
            lineColor: tokens?.["--accent-primary"] ?? "#b4a1dc",
            textColor: tokens?.["--text-primary"] ?? "#e8e7eb",
            background: tokens?.["--bg-canvas"] ?? "#101319",
          },
          secure: [
            "secure",
            "securityLevel",
            "startOnLoad",
            "maxTextSize",
            "maxEdges",
            "themeCSS",
            "htmlLabels",
            "flowchart",
          ],
        });
        const result = await mermaid.render(id, source);
        if (alive) {
          const clean = safeSvg(result.svg);
          setHtml(clean);
          setFailed(!clean);
        }
      })
      .catch(() => {
        if (alive) setFailed(true);
      });
    return () => {
      alive = false;
    };
  }, [source, svg, id, tokens]);
  return failed ? (
    <pre className="diagram-fallback">
      <code>{source}</code>
    </pre>
  ) : html ? (
    <div className="study-diagram" dangerouslySetInnerHTML={{ __html: html }} />
  ) : (
    <div className="diagram-loading">Preparing diagram…</div>
  );
}
export default function MarkdownMessage({
  content,
  onError,
  citations = [],
  onSource,
}: {
  content: string;
  onError: (message: string) => void;
  citations?: Citation[];
  onSource?: (c: Citation) => void;
}) {
  const plugins = usePlugins().status.plugins;
  const labeled = normalizeMath(content).replace(
    /\[S([0-9]+)\](?!\()/g,
    (text, number) =>
      citations.some((c) => c.label === "S" + number)
        ? "[" + ("S" + number) + "](#source-S" + number + ")"
        : text,
  );
  return (
    <Markdown
      skipHtml
      remarkPlugins={[remarkGfm, remarkMath]}
      rehypePlugins={[
        [
          rehypeKatex,
          { trust: false, maxExpand: 500, maxSize: 20, throwOnError: false },
        ],
        [rehypeHighlight, { ignoreMissing: true }],
      ]}
      allowedElements={[
        "p",
        "strong",
        "em",
        "a",
        "ul",
        "ol",
        "li",
        "h1",
        "h2",
        "h3",
        "h4",
        "h5",
        "pre",
        "code",
        "blockquote",
        "hr",
        "table",
        "thead",
        "tbody",
        "tr",
        "th",
        "td",
        "del",
        "br",
        "span",
        "div",
        "math",
        "semantics",
        "annotation",
        "mrow",
        "mi",
        "mo",
        "mn",
        "mtext",
        "ms",
        "mspace",
        "mfrac",
        "msqrt",
        "mroot",
        "msup",
        "msub",
        "msubsup",
        "mover",
        "munder",
        "munderover",
        "mtable",
        "mtr",
        "mtd",
        "menclose",
        "mpadded",
        "mphantom",
        "mstyle",
        "svg",
        "path",
        "g",
        "line",
        "rect",
      ]}
      components={{
        a: ({ href, children }) => (
          <button
            className="markdown-link"
            onClick={() => {
              if (!href) return;
              if (href.startsWith("#source-")) {
                const found = citations.find(
                  (c) => "#source-" + c.label === href,
                );
                if (found) onSource?.(found);
                else
                  onError(
                    "This source label is not available in the saved answer.",
                  );
              } else
                void aiApi
                  .openLink(href)
                  .catch((e) => onError(errorMessage(e)));
            }}
          >
            {children}
          </button>
        ),
        pre: ({ children }) => (
          <div className="study-code-container">{children}</div>
        ),
        code: ({ className, children, node }) => {
          const text = (value: unknown): string => {
            if (typeof value !== "object" || value === null) return "";
            const n = value as { value?: string; children?: unknown[] };
            return n.value ?? n.children?.map(text).join("") ?? "";
          };
          const source = (node ? text(node) : String(children)).replace(
            /\n$/,
            "",
          );
          const language = /language-([\w-]+)/.exec(className ?? "")?.[1];
          if (language === "mermaid" || language === "svg")
            return <Diagram source={source} svg={language === "svg"} />;
          if (
            plugins.richCodeBlocks &&
            language &&
            (richLanguages as readonly string[]).includes(language)
          )
            return (
              <RichBlock language={language as RichLanguage} source={source} />
            );
          if (className?.includes("language-")) {
            const block = (
              <pre>
                <code className={className}>{children}</code>
              </pre>
            );
            return language && runnableLanguages[language.toLowerCase()] ? (
              <RunnableCode language={language} source={source}>
                {block}
              </RunnableCode>
            ) : (
              block
            );
          }
          return <code className={className}>{children}</code>;
        },
      }}
    >
      {labeled}
    </Markdown>
  );
}
