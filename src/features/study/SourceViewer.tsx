import { useEffect, useRef, useState } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import {
  ChevronLeft,
  ChevronRight,
  FolderOpen,
  LoaderCircle,
} from "lucide-react";
import { Modal } from "../../components/Modal";
import { studyApi } from "../../lib/study";
import { api, errorMessage } from "../../lib/ipc";
import type { Citation, SourceView } from "../../lib/study-contracts";
export function SourceViewer({
  citation,
  onClose,
}: {
  citation: Citation;
  onClose: () => void;
}) {
  const [value, setValue] = useState<SourceView | null>(null);
  const [error, setError] = useState("");
  const [page, setPage] = useState(citation.page ?? 1);
  const media = useRef<HTMLMediaElement | null>(null);
  useEffect(() => {
    let alive = true;
    setValue(null);
    setError("");
    void studyApi
      .source({ ...citation, page: citation.page === null ? null : page })
      .then((value) => {
        if (alive) setValue(value);
      })
      .catch((e) => {
        if (alive) setError(errorMessage(e));
      });
    return () => {
      alive = false;
    };
  }, [citation.id, page]);
  const url = value?.assetPath ? convertFileSrc(value.assetPath) : undefined;
  function seek() {
    if (media.current && citation.startSeconds !== null)
      media.current.currentTime = citation.startSeconds;
  }
  return (
    <Modal title={citation.title} onClose={onClose} wide>
      <div className="source-location">
        {citation.page !== null && <span>Page / slide {page}</span>}
        {citation.startSeconds !== null && (
          <span>
            {timeLabel(citation.startSeconds)}
            {citation.endSeconds !== null
              ? " – " + timeLabel(citation.endSeconds)
              : ""}
          </span>
        )}
        <button
          className="text-link"
          onClick={() =>
            void api
              .revealSource(citation.classId, citation.relativePath)
              .catch((e) => setError(errorMessage(e)))
          }
        >
          <FolderOpen size={14} />
          Show in file manager
        </button>
      </div>
      {!value && !error && (
        <p role="status">
          <LoaderCircle className="spin" size={16} />
          Opening local source…
        </p>
      )}
      {error && (
        <p className="notice error" role="alert">
          {error}
        </p>
      )}
      {value?.stale && (
        <p className="notice warning">
          This source changed after the citation was saved. The original cited
          excerpt appears below; this preview shows the current file.
        </p>
      )}
      {value?.previewPng && (
        <>
          <img
            className="source-pdf-page"
            alt={"Source page " + page}
            src={"data:image/png;base64," + value.previewPng}
          />
          <div className="source-page-controls">
            <button
              className="button secondary small"
              disabled={page <= 1}
              onClick={() => setPage((p) => p - 1)}
            >
              <ChevronLeft size={14} />
              Previous page
            </button>
            <button
              className="button secondary small"
              disabled={page >= (value.pageCount ?? 1000)}
              onClick={() => setPage((p) => p + 1)}
            >
              Next page
              <ChevronRight size={14} />
            </button>
          </div>
        </>
      )}
      {url && value?.kind === "video" && (
        <video
          ref={(el) => {
            media.current = el;
          }}
          src={url}
          controls
          onLoadedMetadata={seek}
        />
      )}
      {url && value?.kind === "audio" && (
        <audio
          ref={(el) => {
            media.current = el;
          }}
          src={url}
          controls
          onLoadedMetadata={seek}
        />
      )}
      {url && value?.kind === "image" && (
        <img className="source-image" alt={value.title} src={url} />
      )}
      <blockquote className="cited-excerpt">{citation.excerpt}</blockquote>
      {value?.text && value.kind === "text" && (
        <pre className="source-text">{value.text}</pre>
      )}
    </Modal>
  );
}
export function timeLabel(seconds: number) {
  const value = Math.floor(seconds);
  return Math.floor(value / 60) + ":" + String(value % 60).padStart(2, "0");
}
export function CitationButtons({
  citations,
  onOpen,
}: {
  citations: Citation[];
  onOpen: (c: Citation) => void;
}) {
  return (
    <div className="citation-buttons">
      {citations.map((c) => (
        <button
          key={c.id}
          className="citation-button"
          onClick={() => onOpen(c)}
        >
          <strong>{c.label || "Source"}</strong> {c.title}
          {c.page !== null
            ? " · p. " + c.page
            : c.startSeconds !== null
              ? " · " + timeLabel(c.startSeconds)
              : ""}
        </button>
      ))}
    </div>
  );
}
