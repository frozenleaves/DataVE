import { memo, type ReactNode } from "react";

interface JsonLineProps {
  text: string;
}

const TOKEN_PATTERN =
  /("(?:\\.|[^"\\])*")(\s*:)?|\b(true|false|null)\b|-?\d+(?:\.\d+)?(?:[eE][+-]?\d+)?/g;

function highlight(text: string): ReactNode[] {
  const nodes: ReactNode[] = [];
  let cursor = 0;
  let match: RegExpExecArray | null;
  TOKEN_PATTERN.lastIndex = 0;

  while ((match = TOKEN_PATTERN.exec(text)) !== null) {
    if (match.index > cursor) {
      nodes.push(text.slice(cursor, match.index));
    }

    const [fullMatch, key, colon] = match;
    const token = key ?? fullMatch;
    let className = "json-punctuation";
    if (key) {
      className = "json-key";
    } else if (token === "true" || token === "false" || token === "null") {
      className = "json-literal";
    } else {
      className = "json-number";
    }

    nodes.push(
      <span className={className} key={`${match.index}-${token}`}>
        {token}
      </span>,
    );

    if (colon) {
      nodes.push(
        <span className="json-punctuation" key={`${match.index}-colon`}>
          {colon}
        </span>,
      );
    }
    cursor = match.index + fullMatch.length;
  }

  if (cursor < text.length) {
    nodes.push(text.slice(cursor));
  }
  return nodes;
}

export const JsonLine = memo(function JsonLine({ text }: JsonLineProps) {
  return <span className="json-line-text">{highlight(text)}</span>;
});
