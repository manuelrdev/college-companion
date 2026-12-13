import { useEffect, useRef, useState } from "react";
import { History, X } from "lucide-react";
import { listen } from "@tauri-apps/api/event";
import { nativeAvailable } from "../../lib/ipc";
import {
  resumeApi,
  type ResumePlace,
  type ResumeState,
} from "../../lib/transfer";

const dismissedKey = "college-companion-resume-dismissed";
const phaseLabels = {
  measure: "Measure",
  plan: "Plan",
  teach: "Teach",
  practice: "Practice",
} as const;
export function resumeId(state: Pick<ResumeState, "deviceId" | "updatedAt">) {
  return `${state.deviceId}:${state.updatedAt}`;
}
function isDismissed(state: ResumeState) {
  try {
    return localStorage.getItem(dismissedKey) === resumeId(state);
  } catch {
    return false;
  }
}
export function dismissResume(state: ResumeState) {
  try {
    localStorage.setItem(dismissedKey, resumeId(state));
  } catch {}
}
function ago(iso: string, now = Date.now()) {
  const minutes = Math.max(0, Math.round((now - Date.parse(iso)) / 60000));
  if (minutes < 1) return "just now";
  if (minutes < 60) return `${minutes} min ago`;
  const hours = Math.round(minutes / 60);
  if (hours < 24) return `${hours} h ago`;
  return `${Math.round(hours / 24)} d ago`;
}

/** Saves this computer's place a moment after it settles, skipping repeats. */
export function useRecordPlace(place: ResumePlace | null) {
  const last = useRef("");
  const key = place ? JSON.stringify(place) : "";
  useEffect(() => {
    if (!nativeAvailable || !place || key === last.current) return;
    const timer = window.setTimeout(() => {
      last.current = key;
      void resumeApi.save(place).catch(() => {
        last.current = "";
      });
    }, 1500);
    return () => window.clearTimeout(timer);
  }, [key]);
}

/**
 * "Resume where you stopped on <device>": offered when the other computer recorded
 * a newer place. Checked at start and whenever sync brings in changes.
 */
export function ResumeBanner({
  libraryId,
  classTitle,
  busy,
  onResume,
}: {
  libraryId: string | null;
  classTitle: (id: string) => string | undefined;
  busy: boolean;
  onResume: (state: ResumeState) => void;
}) {
  const [offer, setOffer] = useState<ResumeState | null>(null);
  useEffect(() => {
    if (!nativeAvailable || !libraryId) return;
    let alive = true;
    const check = () =>
      void resumeApi
        .latest()
        .then((state) => {
          if (alive) setOffer(state && !isDismissed(state) ? state : null);
        })
        .catch(() => {});
    check();
    const release = listen("sync://changed", check);
    return () => {
      alive = false;
      void release.then((fn) => fn());
    };
  }, [libraryId]);
  if (!offer) return null;
  const title = classTitle(offer.classId) ?? "your class";
  return (
    <div className="resume-banner" role="status">
      <History size={18} />
      <span>
        <strong>Resume where you stopped on {offer.deviceName}</strong>
        {title} · {phaseLabels[offer.phase]} · {ago(offer.updatedAt)}
      </span>
      <button
        className="button primary small"
        disabled={busy}
        onClick={() => {
          dismissResume(offer);
          setOffer(null);
          onResume(offer);
        }}
      >
        Resume
      </button>
      <button
        className="icon-button"
        aria-label="Dismiss"
        onClick={() => {
          dismissResume(offer);
          setOffer(null);
        }}
      >
        <X size={15} />
      </button>
    </div>
  );
}
