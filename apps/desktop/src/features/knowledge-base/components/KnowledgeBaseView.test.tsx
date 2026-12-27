import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { KnowledgeBaseView } from "./KnowledgeBaseView";

describe("KnowledgeBaseView", () => {
  it("validates empty path, supports Browse, and submits local path with optional label", async () => {
    const onAddSource = vi.fn();
    const onBrowsePath = vi.fn().mockResolvedValue("/Users/dev/Documents/notes");
    render(
      <KnowledgeBaseView
        sources={[]}
        searchHits={[]}
        onAddSource={onAddSource}
        onBrowsePath={onBrowsePath}
        onReindexSource={vi.fn()}
        onRemoveSource={vi.fn()}
        onSearch={vi.fn()}
      />,
    );

    fireEvent.click(screen.getByRole("button", { name: "Link source" }));
    expect(screen.getByRole("alert")).toHaveTextContent("Enter a local file or folder path.");
    expect(onAddSource).not.toHaveBeenCalled();

    fireEvent.click(screen.getByRole("button", { name: "Browse..." }));
    await waitFor(() =>
      expect(screen.getByLabelText("Local source path")).toHaveValue("/Users/dev/Documents/notes"),
    );

    fireEvent.change(screen.getByLabelText("Source label"), {
      target: { value: "Notes" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Link source" }));
    expect(onAddSource).toHaveBeenCalledWith("/Users/dev/Documents/notes", "Notes");
  });

  it("renders source error, reindex/remove controls, and debounced search hits", async () => {
    const onReindexSource = vi.fn();
    const onRemoveSource = vi.fn();
    const onSearch = vi.fn();
    render(
      <KnowledgeBaseView
        sources={[
          {
            id: "src-1",
            path: "/home/dev/bad.pdf",
            label: "Bad PDF",
            status: "error",
            errorMessage: "invalid pdf header",
          },
        ]}
        searchHits={[
          {
            chunkId: "chk-1",
            sourceId: "src-1",
            score: 0.9,
            snippet: "Enterprise SLA target is 99.9% uptime.",
          },
        ]}
        onAddSource={vi.fn()}
        onReindexSource={onReindexSource}
        onRemoveSource={onRemoveSource}
        onSearch={onSearch}
      />,
    );

    expect(screen.getByText("invalid pdf header")).toBeInTheDocument();
    expect(screen.getByText("Enterprise SLA target is 99.9% uptime.")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Reindex" }));
    expect(onReindexSource).toHaveBeenCalledWith("src-1");

    fireEvent.click(screen.getByRole("button", { name: "Remove" }));
    expect(onRemoveSource).toHaveBeenCalledWith("src-1");

    fireEvent.change(screen.getByLabelText("Search knowledge"), {
      target: { value: "uptime" },
    });
    await waitFor(() => expect(onSearch).toHaveBeenCalledWith("uptime"));
  });
});
