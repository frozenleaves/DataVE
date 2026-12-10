import { useEffect, useRef, useState, type ReactNode } from "react";

const PANEL_HEIGHT_KEY = "datave.bottomPanelHeight";
const MIN_HEIGHT = 120;
const DEFAULT_HEIGHT = 212;
const BOTTOM_RESERVED = 170;

function clampHeight(value: number): number {
  const max = Math.max(MIN_HEIGHT, window.innerHeight - BOTTOM_RESERVED);
  return Math.min(max, Math.max(MIN_HEIGHT, value));
}

export function ResizableBottomPanel({ children }: { children: ReactNode }) {
  const [height, setHeight] = useState(() => {
    const saved = Number(window.localStorage.getItem(PANEL_HEIGHT_KEY));
    return Number.isFinite(saved) && saved > 0
      ? clampHeight(saved)
      : DEFAULT_HEIGHT;
  });
  const dragRef = useRef<{ startY: number; startHeight: number } | null>(null);

  useEffect(() => {
    window.localStorage.setItem(PANEL_HEIGHT_KEY, String(height));
  }, [height]);

  useEffect(() => {
    function handleMouseMove(event: MouseEvent) {
      const drag = dragRef.current;
      if (!drag) return;
      setHeight(clampHeight(drag.startHeight - (event.clientY - drag.startY)));
    }

    function handleMouseUp() {
      if (!dragRef.current) return;
      dragRef.current = null;
      document.body.classList.remove("is-resizing-y");
    }

    window.addEventListener("mousemove", handleMouseMove);
    window.addEventListener("mouseup", handleMouseUp);
    return () => {
      window.removeEventListener("mousemove", handleMouseMove);
      window.removeEventListener("mouseup", handleMouseUp);
    };
  }, []);

  return (
    <div className="bottom-panel" style={{ height }}>
      <div
        className="bottom-panel-resizer"
        role="separator"
        aria-orientation="horizontal"
        aria-label="调整下方编辑区高度"
        title="拖拽调整下方编辑区高度，双击复位"
        onMouseDown={(event) => {
          event.preventDefault();
          dragRef.current = { startY: event.clientY, startHeight: height };
          document.body.classList.add("is-resizing-y");
        }}
        onDoubleClick={() => setHeight(DEFAULT_HEIGHT)}
      />
      {children}
    </div>
  );
}
