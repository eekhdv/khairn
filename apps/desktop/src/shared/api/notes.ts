import { callIpc, subscribeIpc } from "./client";
import type {
  DiffOp,
  EnhancedBlock,
  MarkdownExportedEvent,
  SavedMarkdownResponse,
  ShorthandBlock,
  ShorthandChangedEvent,
} from "./types";

export async function upsertShorthandBlock(input: {
  meetingId: string;
  blockId?: string;
  text: string;
  orderIndex: number;
}): Promise<ShorthandBlock> {
  return callIpc<ShorthandBlock>(
    "notes_upsert_shorthand",
    { input },
    () => ({
      id: input.blockId ?? `sh-${Date.now()}-${input.orderIndex}`,
      meetingId: input.meetingId,
      orderIndex: input.orderIndex,
      text: input.text,
      createdAtMs: Date.now(),
      updatedAtMs: Date.now(),
    }),
  );
}

export async function deleteShorthandBlock(
  meetingId: string,
  blockId: string,
): Promise<{ deleted: boolean }> {
  return callIpc<{ deleted: boolean }>(
    "notes_delete_shorthand",
    { input: { meetingId, blockId } },
    () => ({ deleted: true }),
  );
}

export async function enhanceNotesNow(
  meetingId: string,
  blockId?: string,
): Promise<{ queuedJobId: string }> {
  return callIpc<{ queuedJobId: string }>(
    "notes_enhance_now",
    { input: { meetingId, blockId } },
    () => ({ queuedJobId: `job-${Date.now()}` }),
  );
}

export async function exportNotesMarkdown(
  meetingId: string,
): Promise<{ markdown: string; suggestedFilename: string }> {
  return callIpc(
    "notes_export_markdown",
    { input: { meetingId } },
    () => ({ markdown: "", suggestedFilename: "khairn-notes.md" }),
  );
}

export async function saveNotesMarkdownFile(
  meetingId: string,
  options?: { skipSummaryWait?: boolean },
): Promise<SavedMarkdownResponse> {
  return callIpc<SavedMarkdownResponse>(
    "notes_save_markdown_file",
    { input: { meetingId, skipSummaryWait: options?.skipSummaryWait ?? false } },
    () => ({
      status: "saved",
      savedPath: `/Downloads/khairn-${meetingId}.md`,
      filename: `khairn-${meetingId}.md`,
      markdown: "",
    }),
  );
}

export async function cancelQueuedMarkdownExport(
  meetingId: string,
): Promise<{ cancelled: boolean }> {
  return callIpc<{ cancelled: boolean }>(
    "notes_cancel_queued_export",
    { input: { meetingId } },
    () => ({ cancelled: true }),
  );
}

export async function revealSavedMarkdownFile(path: string): Promise<{ opened: boolean }> {
  return callIpc<{ opened: boolean }>(
    "notes_reveal_file",
    { input: { path } },
    () => ({ opened: true }),
  );
}

export function onNotesEnhanced(
  handler: (payload: { meetingId: string; enhancedBlock: EnhancedBlock; diffOps: DiffOp[] }) => void,
) {
  return subscribeIpc("khairn://notes/enhanced", handler);
}

export function onShorthandChanged(handler: (payload: ShorthandChangedEvent) => void) {
  return subscribeIpc("khairn://notes/shorthand-changed", handler);
}

export function onMarkdownExported(handler: (payload: MarkdownExportedEvent) => void) {
  return subscribeIpc("khairn://notes/markdown-exported", handler);
}
