import { callIpc, subscribeIpc } from "./client";
import type { KbIndexProgressEvent, KnowledgeSource, RankedChunkHit } from "./types";

export async function addKbSource(input: {
  path: string;
  label?: string;
}): Promise<KnowledgeSource> {
  return callIpc<KnowledgeSource>("kb_add_source", { input }, () => ({
    id: `src-${Date.now()}`,
    path: input.path,
    label: input.label?.trim() || input.path,
    status: "indexed",
    errorMessage: null,
    updatedAtMs: Date.now(),
  }));
}

export async function removeKbSource(sourceId: string): Promise<{ removed: boolean }> {
  return callIpc<{ removed: boolean }>("kb_remove_source", { input: { sourceId } }, () => ({
    removed: true,
  }));
}

export async function listKbSources(): Promise<KnowledgeSource[]> {
  return callIpc<KnowledgeSource[]>("kb_list_sources", undefined, () => []);
}

export async function reindexKbSource(sourceId: string): Promise<{ queued: boolean }> {
  return callIpc<{ queued: boolean }>("kb_reindex_source", { input: { sourceId } }, () => ({
    queued: true,
  }));
}

export async function searchKb(
  query: string,
  limit = 5,
): Promise<RankedChunkHit[]> {
  if (!query.trim()) return [];
  return callIpc<RankedChunkHit[]>("kb_search", { input: { query, limit } }, () => []);
}

export async function pickKbPath(): Promise<{ path: string | null }> {
  return callIpc<{ path: string | null }>("kb_pick_path", undefined, () => ({ path: null }));
}

export function onKbIndexProgress(handler: (payload: KbIndexProgressEvent) => void) {
  return subscribeIpc("khairn://kb/index-progress", handler);
}
