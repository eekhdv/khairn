import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { SpeakerLabelChip } from "./SpeakerLabelChip";

describe("SpeakerLabelChip", () => {
  it("keeps SelfUser pinned as non-interactive You label", () => {
    render(
      <SpeakerLabelChip
        speaker="selfUser"
        speakerId="remote_1"
        speakerLabel="Wrong"
        onRename={vi.fn()}
      />,
    );
    expect(screen.getByText("You")).toBeInTheDocument();
    expect(screen.queryByRole("button")).not.toBeInTheDocument();
  });

  it("opens rename popover and supports custom typing or 1-click calendar attendee pills", () => {
    const onRename = vi.fn();
    render(
      <SpeakerLabelChip
        speaker="remoteParticipants"
        speakerId="remote_1"
        speakerLabel="Speaker 1"
        calendarAttendees={["Alex Mercer", "Sam Rivera"]}
        existingLabels={["Speaker 1", "Sam Rivera"]}
        onRename={onRename}
      />,
    );

    fireEvent.click(screen.getByRole("button", { name: "Rename Speaker 1" }));
    expect(screen.getByRole("button", { name: "Alex Mercer" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Sam Rivera" })).not.toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Alex Mercer" }));
    expect(onRename).toHaveBeenCalledWith("remote_1", "Alex Mercer");

    fireEvent.click(screen.getByRole("button", { name: "Rename Speaker 1" }));
    const input = screen.getByLabelText("Speaker name");
    fireEvent.change(input, { target: { value: "Taylor" } });
    fireEvent.keyDown(input, { key: "Enter" });
    expect(onRename).toHaveBeenCalledWith("remote_1", "Taylor");
  });
});
