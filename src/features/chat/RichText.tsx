import { lazy, Suspense } from "react";

const MarkdownMessage = lazy(() => import("./MarkdownMessage"));

/** Short Markdown + LaTeX text (review cards, feedback) rendered like chat. */
export function RichText({
  text,
  className = "",
}: {
  text: string;
  className?: string;
}) {
  return (
    <div className={`rich-text ${className}`}>
      <Suspense fallback={<span>{text}</span>}>
        <MarkdownMessage content={text} onError={() => undefined} />
      </Suspense>
    </div>
  );
}
