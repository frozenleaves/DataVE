export type MarkdownViewMode = "source" | "preview" | "split";

interface MarkdownViewToggleProps {
  mode: MarkdownViewMode;
  onChange: (mode: MarkdownViewMode) => void;
}

const modes: { value: MarkdownViewMode; label: string }[] = [
  { value: "source", label: "源码" },
  { value: "preview", label: "预览" },
  { value: "split", label: "对照" },
];

export function MarkdownViewToggle({
  mode,
  onChange,
}: MarkdownViewToggleProps) {
  return (
    <div className="markdown-view-toggle" role="group" aria-label="Markdown 视图">
      {modes.map((item) => (
        <button
          key={item.value}
          type="button"
          className={`markdown-view-button ${
            mode === item.value ? "is-active" : ""
          }`}
          aria-pressed={mode === item.value}
          onClick={() => onChange(item.value)}
        >
          {item.label}
        </button>
      ))}
    </div>
  );
}
