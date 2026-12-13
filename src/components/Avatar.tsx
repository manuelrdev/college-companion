/** A profile picture with a fallback to the learner's initial. */
export function Avatar({
  name,
  url,
  className,
}: {
  name: string;
  url?: string | null;
  className: string;
}) {
  return (
    <span className={`${className}${url ? " has-photo" : ""}`}>
      {url ? (
        <img src={url} alt="" draggable={false} />
      ) : (
        name.trim().charAt(0).toUpperCase()
      )}
    </span>
  );
}
