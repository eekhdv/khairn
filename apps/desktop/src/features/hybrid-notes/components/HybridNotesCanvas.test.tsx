import { render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { HybridNotesCanvas } from "./HybridNotesCanvas";

describe("HybridNotesCanvas", () => {
  it("keeps Layer 0 shorthand text intact alongside Layer 1 AI expansion", () => {
    render(
      <HybridNotesCanvas
        shorthand={[
          {
            id: "sh-1",
            meetingId: "m-1",
            orderIndex: 0,
            text: "launch date",
            createdAtMs: 1,
            updatedAtMs: 1,
          },
        ]}
        enhanced={[
          {
            id: "en-1",
            shorthandBlockId: "sh-1",
            meetingId: "m-1",
            revision: 1,
            content: "launch date — confirmed June 15",
            diffOps: [
              { kind: "equal", text: "launch date" },
              { kind: "insert", text: " — confirmed June 15" },
            ],
            sourceSegmentIds: ["seg-1"],
            modelId: "mock-gemma-4-local",
            createdAtMs: 2,
          },
        ]}
        onAddShorthand={vi.fn()}
        onEnhanceNow={vi.fn()}
        onExportMarkdown={vi.fn()}
      />,
    );

    expect(screen.getByTestId("layer0-shorthand")).toHaveTextContent("launch date");
    expect(screen.getByTestId("layer1-enhanced")).toHaveTextContent("confirmed June 15");
  });
});
