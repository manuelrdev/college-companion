import { useEffect, useRef, useState } from "react";
import {
  Eraser,
  Highlighter,
  ImageUp,
  Paperclip,
  Pen,
  Trash2,
  Undo2,
} from "lucide-react";
import { Modal } from "../../components/Modal";

type Tool = "pen" | "highlighter" | "eraser";
type Stroke = {
  tool: Tool;
  color: string;
  width: number;
  points: [number, number][];
};

export const WIDTH = 1000;
export const HEIGHT = 640;
const COLORS = ["#1f2937", "#2563eb", "#dc2626", "#16a34a", "#f59e0b"];

/** Draws strokes onto a 2D context (pure, testable without a DOM canvas). */
export function paint(ctx: CanvasRenderingContext2D, strokes: Stroke[]) {
  ctx.clearRect(0, 0, WIDTH, HEIGHT);
  for (const s of strokes) {
    if (!s.points.length) continue;
    ctx.save();
    ctx.globalCompositeOperation =
      s.tool === "eraser" ? "destination-out" : "source-over";
    ctx.globalAlpha = s.tool === "highlighter" ? 0.35 : 1;
    ctx.strokeStyle = s.color;
    ctx.lineWidth = s.width;
    ctx.lineCap = "round";
    ctx.lineJoin = "round";
    ctx.beginPath();
    ctx.moveTo(...s.points[0]);
    for (const p of s.points.slice(1)) ctx.lineTo(...p);
    if (s.points.length === 1) ctx.lineTo(s.points[0][0] + 0.1, s.points[0][1]);
    ctx.stroke();
    ctx.restore();
  }
}

/**
 * A drawing pad for annotating a question. The reference image is read-only
 * (strokes live on their own layer); "Attach" flattens both into one PNG.
 */
export function DrawingPad({
  reference,
  onAttach,
  onClose,
}: {
  reference?: string;
  onAttach: (dataUrl: string) => Promise<void> | void;
  onClose: () => void;
}) {
  const ink = useRef<HTMLCanvasElement>(null);
  const [background, setBackground] = useState<string | undefined>(reference);
  const [tool, setTool] = useState<Tool>("pen");
  const [color, setColor] = useState(COLORS[1]);
  const [strokes, setStrokes] = useState<Stroke[]>([]);
  const [busy, setBusy] = useState(false);
  const drawing = useRef<Stroke | null>(null);
  const picker = useRef<HTMLInputElement>(null);
  useEffect(() => {
    const ctx = ink.current?.getContext("2d");
    if (ctx)
      paint(ctx, drawing.current ? [...strokes, drawing.current] : strokes);
  }, [strokes]);
  function point(e: React.PointerEvent<HTMLCanvasElement>): [number, number] {
    const rect = e.currentTarget.getBoundingClientRect();
    return [
      ((e.clientX - rect.left) * WIDTH) / rect.width,
      ((e.clientY - rect.top) * HEIGHT) / rect.height,
    ];
  }
  function redraw() {
    const ctx = ink.current?.getContext("2d");
    if (ctx)
      paint(ctx, drawing.current ? [...strokes, drawing.current] : strokes);
  }
  async function attach() {
    setBusy(true);
    try {
      const out = document.createElement("canvas");
      out.width = WIDTH;
      out.height = HEIGHT;
      const ctx = out.getContext("2d")!;
      ctx.fillStyle = "#ffffff";
      ctx.fillRect(0, 0, WIDTH, HEIGHT);
      if (background) {
        const image = new Image();
        image.src = background;
        await image.decode();
        const scale = Math.min(WIDTH / image.width, HEIGHT / image.height);
        const w = image.width * scale;
        const h = image.height * scale;
        ctx.drawImage(image, (WIDTH - w) / 2, (HEIGHT - h) / 2, w, h);
      }
      if (ink.current) ctx.drawImage(ink.current, 0, 0);
      await onAttach(out.toDataURL("image/png"));
      onClose();
    } finally {
      setBusy(false);
    }
  }
  return (
    <Modal title="Drawing Pad" onClose={onClose} busy={busy} wide>
      <div
        className="drawing-toolbar"
        role="toolbar"
        aria-label="Drawing tools"
      >
        {(
          [
            ["pen", <Pen key="p" size={15} />, "Pen"],
            ["highlighter", <Highlighter key="h" size={15} />, "Highlighter"],
            ["eraser", <Eraser key="e" size={15} />, "Eraser"],
          ] as const
        ).map(([id, icon, label]) => (
          <button
            key={id}
            aria-pressed={tool === id}
            aria-label={label}
            title={label}
            onClick={() => setTool(id)}
          >
            {icon}
          </button>
        ))}
        <span className="drawing-colors" role="group" aria-label="Color">
          {COLORS.map((c) => (
            <button
              key={c}
              aria-label={`Color ${c}`}
              aria-pressed={color === c}
              style={{ background: c }}
              onClick={() => setColor(c)}
            />
          ))}
        </span>
        <button
          aria-label="Undo"
          title="Undo"
          disabled={!strokes.length}
          onClick={() => setStrokes((s) => s.slice(0, -1))}
        >
          <Undo2 size={15} />
        </button>
        <button
          aria-label="Clear"
          title="Clear drawing"
          disabled={!strokes.length}
          onClick={() => setStrokes([])}
        >
          <Trash2 size={15} />
        </button>
        <button
          aria-label="Choose a reference image"
          title="Draw over an image (it stays read-only)"
          onClick={() => picker.current?.click()}
        >
          <ImageUp size={15} />
        </button>
        <input
          ref={picker}
          hidden
          type="file"
          accept="image/png,image/jpeg,image/gif,image/webp"
          onChange={(e) => {
            const file = e.target.files?.[0];
            e.target.value = "";
            if (!file || file.size > 5 * 1024 * 1024) return;
            const reader = new FileReader();
            reader.onload = () => setBackground(String(reader.result));
            reader.readAsDataURL(file);
          }}
        />
      </div>
      <div className="drawing-surface">
        {background && <img src={background} alt="Reference (read-only)" />}
        <canvas
          ref={ink}
          width={WIDTH}
          height={HEIGHT}
          aria-label="Drawing canvas"
          onPointerDown={(e) => {
            e.currentTarget.setPointerCapture(e.pointerId);
            drawing.current = {
              tool,
              color: tool === "highlighter" ? "#facc15" : color,
              width: tool === "eraser" ? 26 : tool === "highlighter" ? 18 : 3,
              points: [point(e)],
            };
            redraw();
          }}
          onPointerMove={(e) => {
            if (!drawing.current) return;
            drawing.current.points.push(point(e));
            redraw();
          }}
          onPointerUp={() => {
            const done = drawing.current;
            drawing.current = null;
            if (done) setStrokes((s) => [...s, done]);
          }}
        />
      </div>
      <div className="modal-actions">
        <small className="muted">
          The attached drawing goes to your Vision model with your next message.
        </small>
        <button className="button secondary" onClick={onClose}>
          Cancel
        </button>
        <button
          className="button primary"
          disabled={busy || (!strokes.length && !background)}
          onClick={() => void attach()}
        >
          <Paperclip size={14} /> Attach drawing
        </button>
      </div>
    </Modal>
  );
}
