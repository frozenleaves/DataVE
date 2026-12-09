import { useEffect, useRef } from "react";
import type { SearchResult } from "../lib/types";

interface FindBarProps {
  query: string;
  result: SearchResult | null;
  currentIndex: number;
  busy: boolean;
  disabled: boolean;
  onQueryChange: (value: string) => void;
  onSearch: () => void;
  onNext: () => void;
  onPrev: () => void;
  onClose: () => void;
}

export function FindBar({
  query,
  result,
  currentIndex,
  busy,
  disabled,
  onQueryChange,
  onSearch,
  onNext,
  onPrev,
  onClose,
}: FindBarProps) {
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    inputRef.current?.focus();
    inputRef.current?.select();
  }, []);

  const hasHits = Boolean(result && result.total_hits > 0);
  const countText = busy
    ? "查找中…"
    : result
      ? result.total_hits > 0
        ? `${currentIndex + 1} / ${result.total_hits.toLocaleString()}${
            result.limit_reached ? "+" : ""
          }`
        : "无结果"
      : "回车查找";

  return (
    <div className="findbar">
      <input
        ref={inputRef}
        value={query}
        onChange={(event) => onQueryChange(event.target.value)}
        onKeyDown={(event) => {
          if (event.key === "Enter") {
            event.preventDefault();
            if (event.shiftKey) {
              onPrev();
            } else {
              onSearch();
            }
          } else if (event.key === "Escape") {
            event.preventDefault();
            onClose();
          }
        }}
        placeholder={disabled ? "索引完成后可查找" : "查找内容"}
        disabled={disabled || busy}
        spellCheck={false}
        aria-label="查找内容"
      />

      <span className={`findbar-count ${hasHits ? "" : "is-empty"}`}>
        {countText}
      </span>

      <div className="findbar-actions">
        <button
          type="button"
          className="icon-button"
          onClick={onPrev}
          disabled={disabled || busy || !hasHits}
          title="上一个 (Shift+F3)"
          aria-label="上一个"
        >
          ↑
        </button>
        <button
          type="button"
          className="icon-button"
          onClick={onNext}
          disabled={disabled || busy || !hasHits}
          title="下一个 (F3)"
          aria-label="下一个"
        >
          ↓
        </button>
        <button
          type="button"
          className="icon-button"
          onClick={onClose}
          title="关闭查找 (Esc)"
          aria-label="关闭查找"
        >
          ×
        </button>
      </div>
    </div>
  );
}
