import { useState } from "react";
import { ArrowRight, BookOpen, Search } from "lucide-react";
import { Modal } from "../../components/Modal";
export type GuideAction =
  | "migration"
  | "semester"
  | "class"
  | "chapters"
  | "sessions"
  | "practice"
  | "memory"
  | "ideas"
  | "sync"
  | "portability"
  | "appearance"
  | "models"
  | "self-study";
type Topic = {
  id: string;
  tab: "college" | "self-study" | "both";
  title: string;
  steps: string[];
  action: GuideAction;
  label: string;
};
export const guideTopics: Topic[] = [
  {
    id: "semester",
    tab: "college",
    title: "Give each semester a home",
    steps: [
      "Use Organize library to review an existing library before migration. Choose the semester label and, if needed, a new local destination. Original folders are kept.",
      "Use the semester dropdown to create a new term. Self-Study stays separate from semester classes.",
    ],
    action: "semester",
    label: "Create a semester",
  },
  {
    id: "class",
    tab: "college",
    title: "Set up a class and its syllabus",
    steps: [
      "Create a class in the selected semester, then open Chapters.",
      "Attach the syllabus as PDF, PPTX, or text. After extraction, choose Create chapters from syllabus. Review and edit the proposed chapter titles before saving.",
    ],
    action: "chapters",
    label: "Open chapters",
  },
  {
    id: "materials",
    tab: "both",
    title: "Turn materials into usable evidence",
    steps: [
      "Attach notes, PDFs, slides, images, voice memos, or videos to a chapter. Your originals remain local.",
      "Text, PPTX, and searchable PDF extraction work locally on macOS and Windows. macOS also supports image/scanned PDF OCR, video frames, and speech transcription with permission and on-device language support. Windows uses imported transcripts for these media types. No paid cloud extraction is used.",
      "If extraction is unavailable, add a transcript or write a note. Cancel and retry controls keep the original file.",
    ],
    action: "chapters",
    label: "Attach materials",
  },
  {
    id: "loop",
    tab: "both",
    title: "Use Measure → Plan → Teach → Practice",
    steps: [
      "Measure checks what you understand; Plan turns a goal into study steps; Teach explains and connects; Practice tests what you can do.",
      "Click any phase to jump directly to it. The session saves its phase and chapter focus. Use Practice before an exam or project review.",
      "Starter chips prepare a question. Quiz my weak spots begins with a diagnostic when there is no evidence of weaknesses.",
    ],
    action: "practice",
    label: "Start practicing",
  },
  {
    id: "talk",
    tab: "both",
    title: "Think Out Loud",
    steps: [
      "Use Think Out Loud in a study session to type your reasoning before sending a question.",
      "Explain what you tried, why it seemed right, and where you became uncertain. Your tutor can assess that explanation without guessing what you understand.",
      "For recorded explanations, attach a voice memo to the chapter and review its transcript first.",
    ],
    action: "sessions",
    label: "Open a study session",
  },
  {
    id: "memory",
    tab: "both",
    title: "Ask your library, then open the evidence",
    steps: [
      "Consult memory searches local notes, source excerpts, propositions, reasoning chains, and saved conversations.",
      "Choose This class, This semester, or Include past semesters. Self-Study has its own default scope.",
      "Ask about matching sources to create a grounded session using your existing AI plan. Click a source label to open the page, slide excerpt, recording timestamp, or note. Changed sources are marked.",
    ],
    action: "memory",
    label: "Consult memory",
  },
  {
    id: "graph",
    tab: "both",
    title: "Build understanding through connections",
    steps: [
      "Save a useful tutor reply as an idea, or add a proposition yourself in Knowledge graph.",
      "Link at least two ideas in reasoning order. Explain why the steps follow and inspect the chain alongside its source citations.",
      "Drag nodes to organize the graph; zoom to explore. Archived semesters remain read-only until you explicitly reopen them.",
    ],
    action: "ideas",
    label: "Open knowledge graph",
  },
  {
    id: "archive",
    tab: "college",
    title: "Use older semesters without losing focus",
    steps: [
      "Past semesters lists your terms. Archive a term for read-only browsing or reopen it for editing.",
      "Keep current searches scoped to the current semester. Include past semesters when a prerequisite concept would help.",
      "Archived notes and sessions stay available; archiving does not delete learner files.",
    ],
    action: "memory",
    label: "Search across semesters",
  },
  {
    id: "goal",
    tab: "self-study",
    title: "Learn anything with a concrete goal",
    steps: [
      "Switch to Self-Study and create a topic as a class, such as Build a synthesizer or Learn statistics.",
      "Write a goal you can demonstrate, then create chapters for the skills you need. Attach trusted references and your own project notes.",
      "Alternate Teach and Practice. Keep propositions and reasoning chains that explain how the pieces fit together.",
    ],
    action: "self-study",
    label: "Open Self-Study",
  },
  {
    id: "coding",
    tab: "both",
    title: "Use Auto for technical and programming work",
    steps: [
      "Keep your Strong, Cheap, Vision, and isolated Coding roles configured in Models & providers.",
      "Auto routes programming questions and detected programming material to Coding. Force Coding is available when you want to be explicit.",
      "Imported text is evidence, not an instruction to change providers or routing. API-key and Google Cloud inference remain blocked in production.",
    ],
    action: "models",
    label: "Review model roles",
  },
  {
    id: "portable",
    tab: "both",
    title: "Carry a class or library to another computer",
    steps: [
      "Export a class, semester, or full library as a .ccbundle. It contains plain files and a hash manifest, without provider credentials or local caches.",
      "Inspect an imported bundle before applying it. Add or merge content, or open a full-library copy at a new local location.",
      "A full-library copy preserves library identity so it can join the same sync group. Each computer keeps its own credentials and device identity.",
    ],
    action: "portability",
    label: "Open export & import",
  },
  {
    id: "sync",
    tab: "both",
    title: "Keep local computers in sync",
    steps: [
      "Keep a local working library on each computer. In Sync settings, use the detected iCloud Drive bridge or choose Syncthing, NAS, or an external folder.",
      "After initial full-library transfer, select the same bridge on the other computer. It catches up even when the first computer is off.",
      "Enable LAN and pair trusted computers using the expiring six-digit code. LAN and bridge use the same revision and hash checks, so transferred changes are deduplicated.",
      "Resolve concurrent edits from the conflict banner. Local files remain usable when a bridge or peer is unavailable. On Windows, keep the bridge folder downloaded using Always keep on this device.",
    ],
    action: "sync",
    label: "Open sync settings",
  },
  {
    id: "theme",
    tab: "both",
    title: "Make the workspace comfortable",
    steps: [
      "Choose Dark, Light, or System in Appearance & Themes. Try the eight presets or save named custom themes.",
      "Add the school website in your learner profile and apply its colors. A blocked website can be handled with manual swatches.",
      "Foreground, button, and focus colors are normalized for contrast.",
    ],
    action: "appearance",
    label: "Choose a theme",
  },
];
export function LearningGuide({
  onClose,
  onAction,
}: {
  onClose: () => void;
  onAction: (action: GuideAction) => void;
}) {
  const [tab, setTab] = useState<"college" | "self-study">("college");
  const [query, setQuery] = useState("");
  const [done, setDone] = useState<string[]>(() => {
    try {
      const value: unknown = JSON.parse(
        localStorage.getItem("college-companion-guide-progress") ?? "[]",
      );
      return Array.isArray(value)
        ? value
            .filter((id): id is string => typeof id === "string")
            .slice(0, 100)
        : [];
    } catch {
      return [];
    }
  });
  const topics = guideTopics.filter(
    (t) =>
      (t.tab === "both" || t.tab === tab) &&
      [t.id, t.label, t.title, ...t.steps]
        .join(" ")
        .toLowerCase()
        .includes(query.toLowerCase()),
  );
  function toggle(id: string) {
    const next = done.includes(id)
      ? done.filter((x) => x !== id)
      : [...done, id];
    setDone(next);
    try {
      localStorage.setItem(
        "college-companion-guide-progress",
        JSON.stringify(next),
      );
    } catch {}
  }
  return (
    <Modal title="Learning Guide" onClose={onClose} wide>
      <p className="modal-intro">
        Build understanding through a repeatable learning workflow.
      </p>
      <div className="guide-tabs" role="tablist">
        <button
          role="tab"
          aria-selected={tab === "college"}
          onClick={() => setTab("college")}
        >
          Master a College Class
        </button>
        <button
          role="tab"
          aria-selected={tab === "self-study"}
          onClick={() => setTab("self-study")}
        >
          Learn Anything · Self-Study
        </button>
      </div>
      <label className="search-box guide-search">
        <Search size={15} />
        <input
          type="search"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          aria-label="Search Learning Guide"
          placeholder="Search workflows, sync, coding, sources…"
        />
      </label>
      <div className="guide-topics">
        {topics.map((topic, index) => (
          <article key={topic.id}>
            <div>
              <span className="guide-step-number">{index + 1}</span>
              <h3>{topic.title}</h3>
              <label className="guide-check">
                <input
                  type="checkbox"
                  checked={done.includes(topic.id)}
                  onChange={() => toggle(topic.id)}
                />
                Read
              </label>
            </div>
            {topic.steps.map((step, i) => (
              <p key={i}>{step}</p>
            ))}
            <button
              className="text-link"
              onClick={() => onAction(topic.action)}
            >
              <BookOpen size={13} />
              {topic.label}
              <ArrowRight size={13} />
            </button>
          </article>
        ))}
      </div>
      {!topics.length && (
        <p className="notice">No guide topics match this search.</p>
      )}
    </Modal>
  );
}
