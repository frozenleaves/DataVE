import { useDeferredValue, useMemo, useRef } from "react";
import DOMPurify from "dompurify";
import { Marked } from "marked";
import { openUrl } from "@tauri-apps/plugin-opener";
import { highlightCode, normalizeFenceLanguage } from "../lib/highlight";

const MAX_PREVIEW_CHARS = 300_000;

const markdown = new Marked({
  gfm: true,
  breaks: false,
});

markdown.use({
  renderer: {
    code({ text, lang }) {
      const language = normalizeFenceLanguage(lang);
      const highlighted = highlightCode(text, language);
      const label = lang?.trim()
        ? `<span class="markdown-code-lang">${escapeHtml(lang.trim())}</span>`
        : "";
      return `<div class="markdown-code-block">${label}<pre><code class="language-${
        language ?? "text"
      }">${highlighted}</code></pre></div>`;
    },
  },
});

function escapeHtml(value: string): string {
  return value
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

function renderMarkdown(source: string): string {
  const raw = markdown.parse(source, { async: false });
  return DOMPurify.sanitize(raw, {
    USE_PROFILES: { html: true },
  });
}

function hasUnclosedFence(source: string): boolean {
  let count = 0;
  for (const line of source.split("\n")) {
    if (/^\s{0,3}(```|~~~)/.test(line)) count += 1;
  }
  return count % 2 === 1;
}

interface MarkdownPreviewProps {
  content: string | null;
  loading: boolean;
}

export function MarkdownPreview({ content, loading }: MarkdownPreviewProps) {
  const deferredContent = useDeferredValue(content);
  const lastGoodHtml = useRef("");

  const rendered = useMemo(() => {
    if (deferredContent === null) {
      return { html: "", failed: false, unclosedFence: false };
    }
    if (deferredContent.length > MAX_PREVIEW_CHARS) {
      return {
        html: "",
        failed: false,
        unclosedFence: false,
        tooLarge: true,
      };
    }

    try {
      const html = renderMarkdown(deferredContent);
      lastGoodHtml.current = html;
      return {
        html,
        failed: false,
        unclosedFence: hasUnclosedFence(deferredContent),
      };
    } catch {
      const fallback =
        lastGoodHtml.current ||
        `<pre class="markdown-fallback">${escapeHtml(deferredContent)}</pre>`;
      return {
        html: fallback,
        failed: true,
        unclosedFence: false,
      };
    }
  }, [deferredContent]);

  if (content === null) {
    return (
      <div className="markdown-preview-pane">
        <div className="viewer-empty">
          {loading ? "载入中…" : "暂无内容"}
        </div>
      </div>
    );
  }

  if ("tooLarge" in rendered) {
    return (
      <div className="markdown-preview-pane">
        <div className="markdown-preview-message">
          文件超过 {MAX_PREVIEW_CHARS.toLocaleString()} 字符，预览已暂停；源码仍可正常编辑。
        </div>
      </div>
    );
  }

  return (
    <div
      className="markdown-preview-pane"
      onClick={(event) => {
        const anchor = (event.target as HTMLElement).closest("a");
        if (!anchor) return;
        const href = anchor.getAttribute("href");
        if (!href) return;
        event.preventDefault();
        if (href.startsWith("#")) {
          const target = document.getElementById(
            decodeURIComponent(href.slice(1)),
          );
          target?.scrollIntoView({ block: "start", behavior: "smooth" });
          return;
        }
        if (/^(https?:|mailto:)/i.test(href)) {
          void openUrl(href).catch(() => undefined);
        }
      }}
    >
      {rendered.failed && (
        <div className="markdown-preview-warning">
          预览遇到不完整语法，已保留上一次可用内容。继续编辑会自动恢复。
        </div>
      )}
      {rendered.unclosedFence && !rendered.failed && (
        <div className="markdown-preview-hint">
          检测到未闭合代码块，预览会继续显示后续内容。
        </div>
      )}
      <article
        className="markdown-preview"
        dangerouslySetInnerHTML={{ __html: rendered.html }}
      />
    </div>
  );
}
