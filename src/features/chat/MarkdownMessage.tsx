import Markdown from "react-markdown";
import remarkGfm from "remark-gfm";
import { aiApi } from "../../lib/ai";
import { errorMessage } from "../../lib/ipc";

export default function MarkdownMessage({
  content,
  onError,
}: {
  content: string;
  onError: (message: string) => void;
}) {
  return (
    <Markdown
      skipHtml
      remarkPlugins={[remarkGfm]}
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
      ]}
      components={{
        a: ({ href, children }) => (
          <button
            className="markdown-link"
            onClick={() => {
              if (href)
                void aiApi
                  .openLink(href)
                  .catch((e) => onError(errorMessage(e)));
            }}
          >
            {children}
          </button>
        ),
      }}
    >
      {content}
    </Markdown>
  );
}
