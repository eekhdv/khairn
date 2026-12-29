import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { HybridNotesCanvas } from "./HybridNotesCanvas";

describe("HybridNotesCanvas", () => {
  it("renders unified borderless title, multiline notes synced on blur, and optional footer", () => {
    const onTitleChange = vi.fn();
    const onTitleBlur = vi.fn();
    const onSyncLines = vi.fn();

    render(
      <HybridNotesCanvas
        title="Design Review"
        shorthand={[]}
        enhanced={[]}
        onTitleChange={onTitleChange}
        onTitleBlur={onTitleBlur}
        onSyncLines={onSyncLines}
        footer={<div>Footer status</div>}
      />,
    );

    const titleInput = screen.getByLabelText("Meeting title");
    fireEvent.change(titleInput, { target: { value: "Weekly Sync" } });
    fireEvent.blur(titleInput);
    expect(onTitleChange).toHaveBeenCalledWith("Weekly Sync");
    expect(onTitleBlur).toHaveBeenCalledTimes(1);

    const notesArea = screen.getByPlaceholderText("Jot agenda bullets before starting...");
    fireEvent.focus(notesArea);
    fireEvent.change(notesArea, {
      target: { value: "• Finalize theme tokens\n- Verify mic capture" },
    });
    fireEvent.blur(notesArea);

    expect(onSyncLines).toHaveBeenCalledWith(["Finalize theme tokens", "Verify mic capture"]);
    expect(screen.getByText("Footer status")).toBeInTheDocument();
  });

  it("keeps Layer 0 shorthand text intact alongside Layer 1 AI expansion and revision", () => {
    render(
      <HybridNotesCanvas
        title="Design Review"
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
            revision: 2,
            content: "launch date — confirmed June 15",
            diffOps: [
              { kind: "equal", text: "launch date" },
              { kind: "insert", text: " — confirmed June 15" },
            ],
            sourceSegmentIds: ["seg-1"],
            modelId: "gemma4:e4b",
            createdAtMs: 2,
          },
        ]}
        isEnhancing={true}
        onTitleChange={vi.fn()}
        onSyncLines={vi.fn()}
      />,
    );

    expect(screen.getByTestId("layer0-shorthand")).toHaveTextContent("launch date");
    const enhanced = screen.getByTestId("layer1-enhanced");
    expect(enhanced).toHaveTextContent("confirmed June 15");
    expect(enhanced).toHaveAttribute("data-revision", "2");
    expect(screen.getByText("Enhancing…")).toBeInTheDocument();
  });
});
