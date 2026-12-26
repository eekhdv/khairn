import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { KnowledgeBaseView } from "./KnowledgeBaseView";

describe("KnowledgeBaseView", () => {
  it("validates empty path and submits local path with optional label", () => {
    const onAddSource = vi.fn();
    render(
      <KnowledgeBaseView
        sources={[]}
        searchHits={[]}
        onAddSource={onAddSource}
        onReindexSource={vi.fn()}
        onRemoveSource={vi.fn()}
        onSearch={vi.fn()}
      />,
    );

    fireEvent.click(screen.getByRole("button", { name: "Link source" }));
    expect(screen.getByRole("alert")).toHaveTextContent("Enter a local file or folder path.");
    expect(onAddSource).not.toHaveBeenCalled();

    fireEvent.change(screen.getByLabelText("Local source path"), {
      target: { value: "/home/dev/specs" },
    });
    fireEvent.change(screen.getByLabelText("Source label"), {
      target: { value: "Specs" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Link source" }));
    expect(onAddSource).toHaveBeenCalledWith("/home/dev/specs", "Specs");
  });

  it("renders source error, reindex/remove controls, and search hits", () => {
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
    expect(onSearch).toHaveBeenCalledWith("uptime");
  });
});
