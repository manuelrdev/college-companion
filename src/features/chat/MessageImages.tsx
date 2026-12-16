import { useEffect, useState } from "react";
import { aiApi, type ImageAttachment } from "../../lib/ai";

/** Thumbnails of images a learner attached to a turn, read through Rust. */
export function MessageImages({
  classId,
  attachments,
}: {
  classId: string;
  attachments: ImageAttachment[];
}) {
  const [urls, setUrls] = useState<Record<string, string | null>>({});
  useEffect(() => {
    let alive = true;
    for (const a of attachments) {
      if (a.id in urls) continue;
      aiApi
        .readImage(classId, a.id)
        .then((url) => alive && setUrls((u) => ({ ...u, [a.id]: url })))
        .catch(() => alive && setUrls((u) => ({ ...u, [a.id]: null })));
    }
    return () => {
      alive = false;
    };
  }, [classId, attachments]);
  return (
    <div className="message-images">
      {attachments.map((a) =>
        urls[a.id] ? (
          <a key={a.id} href={urls[a.id]!} target="_blank" rel="noreferrer">
            <img src={urls[a.id]!} alt="Attached by you" />
          </a>
        ) : (
          <span key={a.id} className="message-image-missing">
            {urls[a.id] === null ? "Image unavailable" : "Loading image…"}
          </span>
        ),
      )}
    </div>
  );
}
