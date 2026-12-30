export const REFUSAL_PATTERNS = [
  "the provided transcript",
  "there is not enough information",
  "does not contain enough",
  "insufficient information",
  "only a greeting",
  "cannot generate a summary",
  "no substantive content",
  "nothing to summarize",
];

export function isRefusalSummary(text: string): boolean {
  const lower = text.trim().toLowerCase();
  return REFUSAL_PATTERNS.some((pattern) => lower.includes(pattern));
}
